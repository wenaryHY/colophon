use super::{Api, Failure, Post, atomic};
use anyhow::{Context, Result, ensure};
use pulldown_cmark::{Event, Parser, Tag};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::path::{Path, PathBuf};
use tokio::{fs, io::AsyncReadExt};

#[derive(Debug, thiserror::Error)]
#[error(
    "remote changed: local revision {0}, remote revision {1}. Run post diff, then pull to a separate file"
)]
pub(super) struct RevisionConflict(i64, i64);

pub async fn local(root: &Path, path: &Path) -> Result<PathBuf> {
    let resolved = fs::canonicalize(root.join(path)).await?;
    ensure!(
        resolved.starts_with(root) && fs::metadata(&resolved).await?.is_file(),
        "path outside workspace or not a file"
    );
    Ok(resolved)
}

fn parse(text: &str) -> Result<(Value, String)> {
    let text = text.trim_start_matches('\u{feff}').replace("\r\n", "\n");
    let (mut body, md) = if let Some(source) = text.strip_prefix("---\n") {
        let (front, md) = source
            .split_once("\n---\n")
            .context("unterminated frontmatter")?;
        let mut v = serde_yaml::from_str::<Value>(front)?;
        ensure!(v.is_object(), "expected YAML mapping");
        v.as_object_mut().unwrap().retain(|k, _| {
            matches!(
                k.as_str(),
                "title"
                    | "slug"
                    | "excerpt"
                    | "category_id"
                    | "tag_ids"
                    | "tags"
                    | "cover"
                    | "cover_media_id"
            )
        });
        (v, md.to_owned())
    } else {
        (json!({}), text)
    };
    if body["title"].is_null()
        && let Some(heading) = md.lines().find_map(|s| s.strip_prefix("# "))
    {
        body["title"] = json!(heading);
    }
    Ok((body, md))
}

fn images(md: &str) -> Result<Vec<(std::ops::Range<usize>, String)>> {
    let parser = Parser::new(md);
    let mut stream = parser.into_offset_iter();
    let mut result = Vec::new();
    while let Some((event, span)) = stream.next() {
        if let Event::Start(Tag::Image { dest_url, id, .. }) = event {
            let dest = dest_url.to_string();
            if dest.is_empty() || dest.starts_with(['/', '#']) || url::Url::parse(&dest).is_ok() {
                continue;
            }
            let bounds = if id.is_empty() {
                span
            } else {
                stream
                    .reference_definitions()
                    .get(&id)
                    .context("missing reference")?
                    .span
                    .clone()
            };
            let raw = &md[bounds.clone()];
            let offset = if id.is_empty() {
                raw.rfind("](").context("invalid image")? + 2
            } else {
                raw.find("]:").context("invalid reference")? + 2
            };
            let start = bounds.start
                + offset
                + raw[offset..]
                    .find(&dest)
                    .context("unsupported escaped image path")?;
            result.push((start..start + dest.len(), dest));
        }
    }
    result.extend(super::obsidian::embeds(md));
    result.sort_by_key(|(span, _)| span.start);
    result.dedup();
    Ok(result)
}

#[derive(Default)]
pub(super) struct PushStats {
    pub uploaded: usize,
    pub reused: usize,
    pub unchanged: bool,
}

struct Prepared {
    body: Value,
    hash: String,
    media: PushStats,
}

async fn prepare(
    api: &Api,
    text: &str,
    base: &Path,
    root: Option<&Path>,
    upload: bool,
    create_tags: bool,
) -> Result<Prepared> {
    let source = text.to_owned();
    let (mut body, mut md, mut files, mut hash) =
        tokio::task::spawn_blocking(move || -> Result<_> {
            let (body, md) = parse(&source)?;
            let files = images(&md)?;
            let mut hash = Sha256::new();
            hash.update(source);
            Ok((body, md, files, hash))
        })
        .await??;
    if let Some(cover) = body.as_object_mut().unwrap().remove("cover") {
        files.push((
            0..0,
            cover.as_str().context("expected a cover file")?.to_owned(),
        ));
    }
    if upload {
        super::obsidian::tags(api, &mut body, create_tags).await?;
    }
    let mut media = PushStats {
        reused: files.len(),
        ..PushStats::default()
    };
    let mut vault = super::obsidian::Vault::default();
    for (span, path) in files.into_iter().rev() {
        let root = root.context("local images require --base-dir")?;
        let wiki = md[span.clone()].starts_with("![[");
        let path = if wiki {
            vault.resolve(root, base, &path).await?
        } else {
            local(root, &base.join(path)).await?
        };
        let (bytes, digest) = super::read_media(&path).await?;
        hash.update(&digest);
        if upload {
            let (item, uploaded) = api.upload_bytes(&path, bytes, digest).await?;
            if uploaded {
                media.uploaded += 1;
                media.reused -= 1;
            }
            if span.is_empty() {
                body["cover_media_id"] = item["id"].clone();
            } else {
                if wiki {
                    let url = item["public_url"].as_str().context("missing media URL")?;
                    md.replace_range(span, &format!("![图片](<{url}>)"));
                    continue;
                }
                md.replace_range(
                    span,
                    item["public_url"].as_str().context("missing media URL")?,
                );
            }
        }
    }
    body["content_md"] = json!(md);
    Ok(Prepared {
        body,
        hash: hex::encode(hash.finalize()),
        media,
    })
}

pub async fn stdin(api: &Api, post: &Post, report: &mut PushStats) -> Result<Value> {
    let mut text = String::new();
    tokio::io::stdin().read_to_string(&mut text).await?;
    let base = if let Post::Push {
        base_dir: Some(dir),
        ..
    } = post
    {
        Some(fs::canonicalize(dir).await?)
    } else {
        None
    };
    let Prepared {
        mut body, media, ..
    } = prepare(
        api,
        &text,
        Path::new(""),
        base.as_deref(),
        true,
        matches!(
            post,
            Post::Push {
                create_tags: true,
                ..
            }
        ),
    )
    .await?;
    *report = media;
    if let Post::Update { id, revision, .. } = post {
        return api.write(Some(id), Some(*revision), body, None).await;
    }
    if let Post::Create {
        title: Some(title), ..
    } = post
    {
        body["title"] = json!(title);
    }
    api.write(None, None, body, None).await
}

struct Workspace {
    root: PathBuf,
    path: PathBuf,
    key: String,
    state: Value,
    file: PathBuf,
    _lock: std::fs::File,
}
impl Workspace {
    async fn open(path: &Path) -> Result<Self> {
        let root = fs::canonicalize(".").await?;
        ensure!(
            path.extension()
                .is_some_and(|v| v.eq_ignore_ascii_case("md")),
            "expected .md"
        );
        let parent = path.parent().context("missing parent")?;
        let resolved = fs::canonicalize(root.join(parent))
            .await?
            .join(path.file_name().context("missing filename")?);
        let key = resolved
            .strip_prefix(&root)?
            .to_str()
            .context("non-UTF8 path")?
            .replace('\\', "/");
        ensure!(
            !fs::symlink_metadata(&resolved)
                .await
                .is_ok_and(|m| m.is_symlink()),
            "symlinks unsupported"
        );
        let file = root.join(".colophon-sync.json");
        let lock = root.join(".colophon-sync.lock");
        let guard = tokio::task::spawn_blocking(move || -> Result<_> {
            let f = std::fs::File::options()
                .write(true)
                .create(true)
                .truncate(false)
                .open(lock)?;
            f.try_lock().context("workspace busy")?;
            Ok(f)
        })
        .await??;
        let state = match fs::read(&file).await {
            Ok(bytes) => serde_json::from_slice(&bytes)?,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => json!({"version":1,"sites":{}}),
            Err(e) => return Err(e.into()),
        };
        ensure!(
            state["version"] == 1 && state["sites"].is_object(),
            "unsupported sync state"
        );
        Ok(Self {
            root,
            path: resolved,
            key,
            state,
            file,
            _lock: guard,
        })
    }

    async fn save(&mut self, api: &Api, result: &Value, hash: &str) -> Result<()> {
        self.state["sites"][&api.site][&self.key] = json!({"post_id":result["id"],"remote_revision":result["revision"],"last_synced_hash":hash});
        atomic(&self.file, &serde_json::to_string_pretty(&self.state)?).await
    }
}

pub async fn publish(api: &Api, path: &Path) -> Result<Value> {
    let mut w = Workspace::open(path).await?;
    let last = &w.state["sites"][&api.site][&w.key];
    let id = last["post_id"].as_str().context(
        "file is not synced to this site; run post push first or specify POST_ID --revision N",
    )?;
    let revision = last["remote_revision"]
        .as_i64()
        .context("missing sync revision")?;
    let text = fs::read_to_string(&w.path).await?;
    let base = w.path.parent().context("missing parent")?;
    let Prepared { hash, .. } = prepare(api, &text, base, Some(&w.root), false, false).await?;
    if last["last_synced_hash"] != hash {
        return Err(Failure(
            5,
            409,
            "local changes; run post push before publishing".into(),
        )
        .into());
    }
    let result = api
        .write(
            Some(id),
            Some(revision),
            json!({"status":"published"}),
            None,
        )
        .await?;
    w.save(api, &result, &hash).await?;
    Ok(result)
}

pub(super) enum Mode<'a> {
    Diff,
    Push {
        create_tags: bool,
        report: &'a mut PushStats,
    },
}

pub async fn sync_file(api: &Api, path: &Path, mode: Mode<'_>) -> Result<Value> {
    let diff = matches!(mode, Mode::Diff);
    let mut w = Workspace::open(path).await?;
    let text = fs::read_to_string(&w.path).await?;
    let last = &w.state["sites"][&api.site][&w.key];
    ensure!(
        last.is_null() || (last["post_id"].is_string() && last["remote_revision"].is_i64()),
        "invalid sync record"
    );
    let id = last["post_id"].as_str();
    let rev = last["remote_revision"].as_i64();
    let remote = if let Some(id) = id {
        match api.post(id).await {
            Ok(post) => post,
            Err(e) if diff && e.downcast_ref::<Failure>().is_some_and(|f| f.0 == 4) => {
                return Ok(json!({"post_id":id,"remote_missing":true}));
            }
            Err(e) => return Err(e),
        }
    } else {
        Value::Null
    };
    let base = w.path.parent().context("missing parent")?;
    let Prepared { hash, media, .. } =
        prepare(api, &text, base, Some(&w.root), false, false).await?;
    let Mode::Push {
        create_tags,
        report,
    } = mode
    else {
        return Ok(
            json!({"post_id":id,"revision":rev,"remote_revision":remote["revision"],"modified":last["last_synced_hash"]!=hash,"remote_changed":remote["revision"].as_i64()!=rev}),
        );
    };
    if remote["revision"].as_i64() != rev {
        return Err(RevisionConflict(
            rev.unwrap_or_default(),
            remote["revision"]
                .as_i64()
                .context("missing remote revision")?,
        )
        .into());
    }
    if id.is_some() {
        ensure!(
            remote["status"] == "draft" && remote["content_document"].is_null(),
            "push only supports Markdown drafts"
        );
        if last["last_synced_hash"] == hash {
            *report = PushStats {
                unchanged: true,
                ..media
            };
            return Ok(remote);
        }
    }
    if id.is_none()
        && w.state["sites"][&api.site]
            .as_object()
            .is_some_and(|m| m.values().any(|v| v["last_synced_hash"] == hash))
    {
        return Err(Failure(5, 409, "possible rename; use post bind".into()).into());
    }
    let Prepared {
        body: mut data,
        hash: current,
        media,
    } = prepare(api, &text, base, Some(&w.root), true, create_tags).await?;
    *report = media;
    ensure!(current == hash, "media changed while preparing push");
    if data["title"].is_null() {
        data["title"] = json!(path.file_stem().unwrap());
    }
    let nonce = hex::encode(Sha256::digest(format!("{}:{}:{hash}", api.site, w.key)));
    let result = api
        .write(id, rev, data, id.is_none().then_some(nonce.as_str()))
        .await?;
    if id.is_none() && result["revision"] != 1 {
        return Err(Failure(5, 409, "existing remote draft changed".into()).into());
    }
    w.save(api, &result, &hash).await?;
    Ok(result)
}

pub async fn pull(api: &Api, id: &str, path: &Path) -> Result<Value> {
    let mut w = Workspace::open(path).await?;
    let last = &w.state["sites"][&api.site][&w.key];
    if fs::try_exists(&w.path).await? {
        ensure!(
            last["post_id"] == id,
            "refusing to overwrite unrelated file"
        );
        let local = fs::read_to_string(&w.path).await?;
        let Prepared { hash, .. } = prepare(
            api,
            &local,
            w.path.parent().unwrap(),
            Some(&w.root),
            false,
            false,
        )
        .await?;
        if last["last_synced_hash"] != hash {
            return Err(Failure(5, 409, "local changes".into()).into());
        }
    }
    let post = api.post(id).await?;
    ensure!(
        post["content_document"].is_null(),
        "cannot flatten structured content"
    );
    let front = json!({"title":post["title"],"slug":post["slug"],"cover_media_id":post["cover_media_id"],"excerpt":post["excerpt"]});
    let text = format!(
        "---\n{}---\n{}",
        serde_yaml::to_string(&front)?,
        post["content_md"].as_str().context("missing Markdown")?
    );
    let Prepared { hash, .. } = prepare(
        api,
        &text,
        w.path.parent().unwrap(),
        Some(&w.root),
        false,
        false,
    )
    .await?;
    atomic(&w.path, &text).await?;
    w.save(api, &post, &hash).await?;
    Ok(post)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn image_ranges_skip_examples_and_remote_urls() {
        let text =
            "![a](a.png)\n![b][ref]\n\n[ref]: b.jpg\n\n`![x](c)`\n![d](https://example.org/x)";
        let spans = images(text).unwrap();
        assert_eq!(spans.len(), 2);
        for (span, path) in spans {
            assert_eq!(&text[span], path);
        }
    }
}

pub async fn bind(api: &Api, path: &Path, id: &str, revision: i64) -> Result<Value> {
    let mut w = Workspace::open(path).await?;
    let post = api.post(id).await?;
    ensure!(
        post["status"] == "draft" && post["content_type"] == "post",
        "expected draft"
    );
    if post["revision"] != revision {
        return Err(Failure(5, 409, "remote changed".into()).into());
    }
    ensure!(
        fs::metadata(&w.path).await?.is_file(),
        "expected Markdown file"
    );
    let entries = &mut w.state["sites"][&api.site];
    ensure!(
        entries[&w.key].is_null() || entries[&w.key]["post_id"] == id,
        "different post already bound"
    );
    if let Some(m) = entries.as_object_mut() {
        m.retain(|_, entry| entry["post_id"] != id);
    }
    w.save(api, &post, "").await?;
    Ok(json!({"post_id":id,"remote_revision":revision}))
}

pub async fn plan(api: &Api) -> Result<Value> {
    let state: Value = serde_json::from_slice(&fs::read(".colophon-sync.json").await?)?;
    let mut plan = serde_json::Map::new();
    if let Some(map) = state["sites"][&api.site].as_object() {
        for key in map.keys() {
            let path = Path::new(key);
            let diff = if fs::try_exists(path).await? {
                sync_file(api, path, Mode::Diff).await?
            } else {
                json!({"local_missing":true})
            };
            plan.insert(key.clone(), diff);
        }
    }
    Ok(Value::Object(plan))
}
