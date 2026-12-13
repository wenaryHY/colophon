use super::{Api, send, sync::local};
use anyhow::{Context, Result, bail, ensure};
use pulldown_cmark::{Event, Parser, Tag, TagEnd};
use serde_json::{Value, json};
use std::{
    collections::HashMap,
    ops::Range,
    path::{Component, Path, PathBuf},
};
use tokio::fs;

pub fn embeds(md: &str) -> Vec<(Range<usize>, String)> {
    let mut files = Vec::new();
    let mut protected = 0usize;
    let mut end = 0;
    for (event, span) in Parser::new(md).into_offset_iter() {
        match event {
            Event::Start(Tag::CodeBlock(_) | Tag::Link { .. } | Tag::Image { .. }) => {
                protected += 1;
            }
            Event::End(TagEnd::CodeBlock | TagEnd::Link | TagEnd::Image) => protected -= 1,
            Event::Text(_) if protected == 0 => {
                for (offset, _) in md[span.clone()].match_indices('!') {
                    let start = span.start + offset;
                    if start < end || md[..start].ends_with('\\') {
                        continue;
                    }
                    let Some(raw) = md[start..]
                        .strip_prefix("![[")
                        .and_then(|s| s.lines().next())
                        .and_then(|s| s.split_once("]]").map(|p| p.0))
                    else {
                        continue;
                    };
                    let path = raw.split('|').next().unwrap_or_default().trim();
                    let ext = Path::new(path)
                        .extension()
                        .and_then(|v| v.to_str())
                        .unwrap_or_default()
                        .to_ascii_lowercase();
                    if matches!(ext.as_str(), "jpg" | "jpeg" | "webp" | "gif" | "png") {
                        end = start + raw.len() + 5;
                        files.push((start..end, path.to_owned()));
                    }
                }
            }
            _ => {}
        }
    }
    files
}

#[derive(Default)]
pub struct Vault {
    index: Option<HashMap<std::ffi::OsString, Vec<PathBuf>>>,
}
impl Vault {
    pub async fn resolve(&mut self, root: &Path, base: &Path, name: &str) -> Result<PathBuf> {
        let path = Path::new(name);
        ensure!(
            path.components()
                .all(|c| matches!(c, Component::Normal(_) | Component::CurDir)),
            "expected vault-relative image"
        );
        for candidate in [base.join(path), root.join(path)] {
            if fs::try_exists(&candidate).await? {
                return local(root, &candidate).await;
            }
        }
        if self.index.is_none() {
            let mut dirs = vec![root.to_owned()];
            let mut index = HashMap::new();
            while let Some(dir) = dirs.pop() {
                let mut entries = fs::read_dir(dir).await?;
                while let Some(entry) = entries.next_entry().await? {
                    if entry.file_name().to_string_lossy().starts_with('.') {
                        continue;
                    }
                    let kind = entry.file_type().await?;
                    if kind.is_dir() {
                        dirs.push(entry.path());
                    } else if kind.is_file() {
                        index
                            .entry(entry.file_name())
                            .or_insert_with(Vec::new)
                            .push(entry.path());
                    }
                }
            }
            self.index = Some(index);
        }
        let mut hits = self
            .index
            .as_ref()
            .and_then(|m| m.get(path.file_name()?))
            .into_iter()
            .flatten()
            .filter(|p| p.ends_with(path));
        let first = hits
            .next()
            .with_context(|| format!("missing vault image: {name}"))?;
        ensure!(
            hits.next().is_none(),
            "ambiguous image {name}; specify its vault-relative path"
        );
        local(root, first).await
    }
}

pub async fn tags(api: &Api, body: &mut Value, create: bool) -> Result<()> {
    let Some(raw) = body
        .as_object_mut()
        .context("invalid frontmatter")?
        .remove("tags")
    else {
        return Ok(());
    };
    let names = match raw {
        Value::String(s) => vec![s],
        Value::Array(list) => list
            .into_iter()
            .map(|v| v.as_str().map(String::from).context("expected tag name"))
            .collect::<Result<Vec<_>>>()?,
        Value::Null => return Ok(()),
        _ => bail!("tags must be a string or a list"),
    };
    let mut ids = match body.get("tag_ids") {
        Some(v) => serde_json::from_value::<Vec<String>>(v.clone())?,
        None => Vec::new(),
    };
    let tags = send(api.client.get(format!("{}/api/v1/tags", api.url))).await?;
    let mut known = HashMap::new();
    for tag in tags.as_array().context("invalid tag list")? {
        known.insert(
            tag["name"].as_str().context("invalid tag name")?.to_owned(),
            tag["id"].as_str().context("invalid tag id")?.to_owned(),
        );
    }
    for name in names {
        let name = name.trim().trim_start_matches('#').trim();
        ensure!(!name.is_empty(), "empty tag");
        let id = if let Some(id) = known.get(name) {
            id.clone()
        } else {
            ensure!(
                create,
                "unknown tag {name}; use post push --create-tags with taxonomy:write"
            );
            ensure!(
                api.scopes.iter().any(|s| s == "taxonomy:write"),
                "creating tags requires taxonomy:write"
            );
            let tag = send(
                api.client
                    .post(api.admin("tags"))
                    .json(&json!({"name":name})),
            )
            .await?;
            let id = tag["id"]
                .as_str()
                .context("missing created tag id")?
                .to_owned();
            known.insert(name.to_owned(), id.clone());
            id
        };
        if !ids.contains(&id) {
            ids.push(id);
        }
    }
    body["tag_ids"] = json!(ids);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn wiki_images_skip_code_and_links() {
        let md = "![[图 一.png|400]]\n\n\x60![[inline.jpg]]\x60\n\n~~~\n![[fenced.png]]\n~~~\n\n![[note]] ![[a/b.jpeg]]";
        let refs = embeds(md);
        assert_eq!(refs.len(), 2);
        assert_eq!(&md[refs[0].0.clone()], "![[图 一.png|400]]");
        assert_eq!(refs[1].1, "a/b.jpeg");
    }
}
