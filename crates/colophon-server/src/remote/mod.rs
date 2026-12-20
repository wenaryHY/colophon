use anyhow::{Context, Result, bail, ensure};
use reqwest::{Client, RequestBuilder};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::path::{Path, PathBuf};
use tokio::fs;

mod mcp;
mod obsidian;
mod receipt;
mod sync;

#[derive(clap::Args)]
pub struct Options {
    /// Override the remote site URL.
    #[arg(long, global = true)]
    url: Option<String>,
    /// Select a saved connection profile.
    #[arg(long, global = true, default_value = "default")]
    profile: String,
    /// Print machine-readable JSON.
    #[arg(long, global = true)]
    json: bool,
}
pub struct Remote {
    options: Options,
    action: Action,
}
impl Remote {
    #[must_use]
    pub fn new(options: Options, action: Action) -> Self {
        Self { options, action }
    }
}
#[derive(clap::Subcommand)]
pub enum Action {
    /// Check a key and remember its environment variable, never its value.
    Login {
        #[arg(long, default_value = "COLOPHON_API_KEY")]
        key_env: String,
    },
    /// Manage remote posts and sync local Markdown drafts.
    #[command(subcommand)]
    Post(Post),
    /// Start the remote MCP server on stdio.
    Mcp {
        #[arg(long)]
        allow_publish: bool,
        #[arg(long)]
        allow_delete: bool,
        #[arg(long)]
        workspace: Option<PathBuf>,
    },
    /// List and upload media on the remote site.
    #[command(subcommand)]
    Media(Media),
}
#[derive(clap::Subcommand)]
pub enum Media {
    /// List remote media files.
    List,
    /// Upload a local file to the media library.
    Upload { path: PathBuf },
}
#[derive(clap::Subcommand)]
pub enum Post {
    /// List post summaries and tags.
    List {
        #[arg(long, default_value_t = 1)]
        page: u32,
    },
    /// Fetch one post with its full content.
    Get { id: String },
    /// Create a draft from standard input.
    Create {
        #[arg(long)]
        title: Option<String>,
        #[arg(long, required = true)]
        stdin: bool,
    },
    /// Update a draft from standard input at a specific revision.
    Update {
        id: String,
        #[arg(long)]
        revision: i64,
        #[arg(long, required = true)]
        stdin: bool,
    },
    /// Push Markdown and local images to a remote draft.
    Push {
        path: Option<PathBuf>,
        #[arg(long, conflicts_with = "path")]
        stdin: bool,
        #[arg(long)]
        base_dir: Option<PathBuf>,
        /// Create missing frontmatter tags with taxonomy:write.
        #[arg(long)]
        create_tags: bool,
    },
    /// Save a remote post as a local Markdown file.
    Pull { id: String, path: PathBuf },
    /// Report local and remote changes for tracked files. Never writes content.
    Sync,
    /// Associate a renamed file with an existing draft after checking its revision.
    Bind {
        path: PathBuf,
        id: String,
        #[arg(long)]
        revision: i64,
    },
    /// Compare local and remote changes without writing.
    Diff { path: PathBuf },
    /// Create a temporary draft preview link.
    Preview { id: String },
    /// Publish a synced Markdown file, or use a post ID with --revision.
    Publish {
        #[arg(value_name = "FILE_OR_ID")]
        target: String,
        #[arg(long)]
        revision: Option<i64>,
    },
    /// Return a published post to draft status.
    Unpublish {
        id: String,
        #[arg(long)]
        revision: i64,
    },
}
#[derive(Clone)]
struct Api {
    client: Client,
    url: String,
    site: String,
    scopes: Vec<String>,
}

fn profile_file(name: &str) -> Result<PathBuf> {
    ensure!(
        !name.is_empty()
            && name
                .bytes()
                .all(|c| c.is_ascii_alphanumeric() || c == b'-' || c == b'_'),
        "invalid profile name"
    );
    let root = std::env::var_os("APPDATA")
        .or_else(|| std::env::var_os("XDG_CONFIG_HOME"))
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|p| PathBuf::from(p).join(".config")))
        .context("no user config directory")?;
    ensure!(root.is_absolute(), "expected absolute config directory");
    Ok(root.join("colophon").join(format!("{name}.json")))
}

impl Api {
    async fn connect(args: &Remote) -> Result<Self> {
        let file = profile_file(&args.options.profile)?;
        let profile: Value = match fs::read(&file).await {
            Ok(b) => serde_json::from_slice(&b)?,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Value::Null,
            Err(e) => return Err(e.into()),
        };
        let raw = args
            .options
            .url
            .clone()
            .or_else(|| std::env::var("COLOPHON_URL").ok())
            .or_else(|| profile["url"].as_str().map(String::from))
            .context("provide --url or COLOPHON_URL")?;
        let parsed = url::Url::parse(&raw)?;
        ensure!(
            parsed.username().is_empty()
                && parsed.password().is_none()
                && parsed.path() == "/"
                && parsed.query().is_none()
                && parsed.fragment().is_none(),
            "expected a site origin"
        );
        ensure!(
            parsed.scheme() == "https"
                || (parsed.scheme() == "http"
                    && matches!(parsed.host_str(), Some("127.0.0.1" | "localhost" | "[::1]"))),
            "use HTTPS outside loopback"
        );
        let url = parsed.origin().ascii_serialization();
        let variable = match &args.action {
            Action::Login { key_env } => key_env.as_str(),
            _ if profile["url"] == url => profile["key_env"].as_str().unwrap_or("COLOPHON_API_KEY"),
            _ => "COLOPHON_API_KEY",
        };
        ensure!(
            variable.starts_with("COLOPHON_")
                && variable.ends_with("_KEY")
                && variable
                    .bytes()
                    .all(|c| c.is_ascii_alphanumeric() || c == b'_'),
            "use COLOPHON_*_KEY"
        );
        let key = if matches!(args.action, Action::Login { .. }) {
            std::env::var(variable)
        } else {
            std::env::var("COLOPHON_API_KEY").or_else(|_| std::env::var(variable))
        }
        .context("missing API key environment variable")?;
        ensure!(!key.trim().is_empty(), "empty API key");
        let mut value = reqwest::header::HeaderValue::from_str(key.trim())?;
        value.set_sensitive(true);
        let mut headers = reqwest::header::HeaderMap::new();
        headers.insert("x-api-key", value);
        let client = Client::builder()
            .redirect(reqwest::redirect::Policy::none())
            .default_headers(headers)
            .timeout(std::time::Duration::from_mins(1))
            .build()?;
        let caps = send(client.get(format!("{url}/api/v1/admin/capabilities"))).await?;
        let site = caps["site"].as_str().context("missing site id")?.to_owned();
        let scopes = serde_json::from_value(caps["scopes"].clone())?;
        if matches!(args.action, Action::Login { .. }) {
            fs::create_dir_all(file.parent().context("invalid config path")?).await?;
            atomic(&file, &json!({"url":url,"key_env":variable}).to_string()).await?;
        }
        Ok(Self {
            client,
            url,
            site,
            scopes,
        })
    }
    fn admin(&self, path: &str) -> String {
        format!("{}/api/v1/admin/{path}", self.url)
    }
    async fn get(&self, path: &str) -> Result<Value> {
        send(self.client.get(self.admin(path))).await
    }
    async fn list_posts(&self, page: u32) -> Result<Value> {
        let mut result = self
            .get(&format!("posts?content_type=post&page={page}"))
            .await?;
        // Older servers include the complete article in each row.
        if let Some(items) = result["items"].as_array_mut() {
            for row in items.iter_mut().filter_map(Value::as_object_mut) {
                for field in [
                    "content_md",
                    "content_html",
                    "content_document",
                    "custom_html_source",
                ] {
                    row.remove(field);
                }
            }
        }
        Ok(result)
    }
    async fn post(&self, id: &str) -> Result<Value> {
        self.get(&format!("posts/{}", safe_id(id)?)).await
    }
    async fn write(
        &self,
        id: Option<&str>,
        revision: Option<i64>,
        body: Value,
        nonce: Option<&str>,
    ) -> Result<Value> {
        let mut req = if let Some(id) = id {
            self.client
                .patch(self.admin(&format!("posts/{}", safe_id(id)?)))
                .header(
                    "if-match",
                    revision.context("revision required")?.to_string(),
                )
        } else {
            self.client.post(self.admin("posts"))
        };
        if let Some(key) = nonce {
            req = req.header("idempotency-key", key);
        }
        send(req.json(&body)).await
    }
    async fn preview(&self, id: &str) -> Result<Value> {
        let mut result = send(
            self.client
                .post(self.admin(&format!("posts/{}/preview-token", safe_id(id)?))),
        )
        .await?;
        result["url"] = json!(format!(
            "{}{}",
            self.url,
            result["url"].as_str().context("missing preview link")?
        ));
        Ok(result)
    }
    async fn upload(&self, path: &Path) -> Result<Value> {
        let (bytes, hash) = read_media(path).await?;
        Ok(self.upload_bytes(path, bytes, hash).await?.0)
    }
    async fn upload_bytes(
        &self,
        path: &Path,
        bytes: Vec<u8>,
        hash: String,
    ) -> Result<(Value, bool)> {
        let name = path
            .file_name()
            .and_then(|p| p.to_str())
            .context("invalid media filename")?
            .to_owned();
        match self.get(&format!("media/sha256-{hash}")).await {
            Ok(item) => return Ok((item, false)),
            Err(e) if e.downcast_ref::<Failure>().is_some_and(|f| f.0 == 4) => {}
            Err(e) => return Err(e),
        }
        let part = reqwest::multipart::Part::bytes(bytes).file_name(name);
        let item = send(
            self.client
                .post(self.admin("media"))
                .header("x-source-sha256", hash)
                .multipart(reqwest::multipart::Form::new().part("file", part)),
        )
        .await?;
        Ok((item, true))
    }
}

fn safe_id(id: &str) -> Result<&str> {
    ensure!(
        !id.is_empty()
            && id
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_'),
        "invalid id"
    );
    Ok(id)
}
#[derive(Debug, thiserror::Error)]
#[error("HTTP {1} (request {2})")]
struct Failure(i32, u16, String);
async fn send(req: RequestBuilder) -> Result<Value> {
    // Only replay reads. A write may already have reached the upstream service.
    let response = if let Some(copy) = req.try_clone()
        && copy.build()?.method() == reqwest::Method::GET
    {
        let mut response = req.try_clone().context("missing request")?.send().await?;
        for attempt in 0..3 {
            if response.status() != reqwest::StatusCode::TOO_MANY_REQUESTS {
                break;
            }
            let delay = response
                .headers()
                .get("retry-after")
                .and_then(|v| v.to_str().ok())
                .and_then(|s| s.parse::<u64>().ok())
                .map_or_else(
                    || std::time::Duration::from_millis(500 << attempt),
                    std::time::Duration::from_secs,
                );
            if delay.as_secs() > 5 {
                break;
            }
            tokio::time::sleep(delay).await;
            response = req.try_clone().context("missing request")?.send().await?;
        }
        response
    } else {
        req.send().await?
    };
    let status = response.status().as_u16();
    let value = response.json::<Value>().await.unwrap_or(Value::Null);
    if !(200..300).contains(&status) {
        let code = match status {
            401 | 403 => 3,
            404 => 4,
            409 | 412 => 5,
            429 => 7,
            400..=499 => 2,
            _ => 7,
        };
        return Err(Failure(
            code,
            status,
            value["request_id"].as_str().unwrap_or("-").to_owned(),
        )
        .into());
    }
    ensure!(!value.is_null(), "invalid server response");
    Ok(value.get("data").cloned().unwrap_or(value))
}

async fn atomic(path: &Path, text: &str) -> Result<()> {
    let tmp = path.with_extension(format!("{}.tmp", uuid::Uuid::new_v4()));
    fs::write(&tmp, text).await?;
    if let Err(e) = fs::rename(&tmp, path).await {
        let _ = fs::remove_file(tmp).await;
        return Err(e.into());
    }
    Ok(())
}

impl Remote {
    pub async fn run(self) -> Result<()> {
        match self.execute().await {
            Ok(Some(data)) => {
                if self.options.json {
                    println!("{data}");
                } else {
                    println!("{}", serde_json::to_string_pretty(&data)?);
                }
            }
            Ok(None) => {}
            Err(e) => {
                let code = if e.is::<sync::RevisionConflict>() {
                    5
                } else {
                    e.downcast_ref::<Failure>()
                        .map_or_else(|| if e.is::<reqwest::Error>() { 6 } else { 2 }, |err| err.0)
                };
                let message = if code == 6 {
                    "network error".to_owned()
                } else {
                    e.to_string()
                };
                eprintln!("{}", json!({"code":code,"error":message}));
                std::process::exit(code);
            }
        }
        Ok(())
    }

    async fn execute(&self) -> Result<Option<Value>> {
        let api = Api::connect(self).await?;
        let mut report = sync::PushStats::default();
        let value = match &self.action {
            Action::Login { .. } => json!({"site":api.site,"url":api.url,"scopes":api.scopes}),
            Action::Media(Media::List) => api.get("media").await?,
            Action::Media(Media::Upload { path }) => api.upload(path).await?,
            Action::Mcp {
                allow_publish,
                allow_delete,
                workspace,
            } => {
                mcp::serve(api, *allow_publish, *allow_delete, workspace.clone()).await?;
                return Ok(None);
            }
            Action::Post(post) => match post {
                Post::List { page } => api.list_posts(*page).await?,
                Post::Get { id } => api.post(id).await?,
                Post::Preview { id } => api.preview(id).await?,
                Post::Publish {
                    target,
                    revision: None,
                } => sync::publish(&api, Path::new(target)).await?,
                Post::Publish {
                    target: id,
                    revision: Some(revision),
                }
                | Post::Unpublish { id, revision } => {
                    let status = if matches!(post, Post::Publish { .. }) {
                        "published"
                    } else {
                        "draft"
                    };
                    api.write(Some(id), Some(*revision), json!({"status":status}), None)
                        .await?
                }
                Post::Pull { id, path } => sync::pull(&api, id, path).await?,
                Post::Bind { path, id, revision } => sync::bind(&api, path, id, *revision).await?,
                Post::Sync => sync::plan(&api).await?,
                Post::Diff { path } => sync::sync_file(&api, path, sync::Mode::Diff).await?,
                Post::Push {
                    path: Some(path),
                    create_tags,
                    ..
                } => {
                    sync::sync_file(
                        &api,
                        path,
                        sync::Mode::Push {
                            report: &mut report,
                            create_tags: *create_tags,
                        },
                    )
                    .await?
                }
                Post::Push {
                    path: None,
                    stdin: false,
                    ..
                } => bail!("provide a file or --stdin"),
                _ => sync::stdin(&api, post, &mut report).await?,
            },
        };
        if !self.options.json && matches!(self.action, Action::Post(Post::Push { .. })) {
            receipt::print(&api, &self.options, &value, &report).await;
            return Ok(None);
        }
        Ok(Some(value))
    }
}

async fn read_media(path: &Path) -> Result<(Vec<u8>, String)> {
    let bytes = fs::read(path).await?;
    Ok(tokio::task::spawn_blocking(move || {
        let hash = hex::encode(Sha256::digest(&bytes));
        (bytes, hash)
    })
    .await?)
}
