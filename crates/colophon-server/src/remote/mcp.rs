use super::{Api, safe_id, send, sync};
use anyhow::{Context, Result, bail, ensure};
use rmcp::{
    ErrorData, RoleServer, ServerHandler, ServiceExt,
    model::{
        CallToolRequestParams, CallToolResult, Content, ListToolsResult, PaginatedRequestParams,
        ServerCapabilities, ServerInfo, Tool,
    },
    service::RequestContext,
};
use serde_json::{Value, json};
use std::path::{Path, PathBuf};

struct Agent {
    api: Api,
    publish: bool,
    delete: bool,
    workspace: Option<PathBuf>,
}

pub async fn serve(
    api: Api,
    publish: bool,
    delete: bool,
    workspace: Option<PathBuf>,
) -> Result<()> {
    let workspace = match workspace {
        Some(p) => Some(tokio::fs::canonicalize(p).await?),
        None => None,
    };
    let service = Agent {
        api,
        publish,
        delete,
        workspace,
    }
    .serve(rmcp::transport::stdio())
    .await?;
    service.waiting().await?;
    Ok(())
}

impl Agent {
    fn tools(&self) -> Vec<Tool> {
        let mut tools = Vec::new();
        let has = |scope: &str| self.api.scopes.iter().any(|s| s == scope);
        let mut add = |name: &'static str,
                       description: &'static str,
                       fields: &[&str],
                       required: &[&str]| {
            let mut props = serde_json::Map::new();
            for field in fields {
                props.insert(
                    (*field).to_owned(),
                    json!({"type":if *field=="revision"{"integer"}else{"string"}}),
                );
            }
            let schema = json!({"type":"object","properties":props,"required":required,"additionalProperties":false});
            tools.push(Tool::new(
                name,
                description,
                schema.as_object().unwrap().clone(),
            ));
        };
        add(
            "list_taxonomies",
            "List public categories and tags",
            &[],
            &[],
        );
        if has("posts:drafts") {
            add("list_posts", "List articles including drafts", &[], &[]);
            add(
                "get_post",
                "Read one article and revision",
                &["id"],
                &["id"],
            );
            add(
                "diff_post",
                "Compare supplied Markdown to the remote version",
                &["id", "content_md"],
                &["id", "content_md"],
            );
            if has("posts:preview") {
                add(
                    "get_preview_url",
                    "Create a ten-minute private draft link",
                    &["id"],
                    &["id"],
                );
            }
            if has("posts:write") {
                add(
                    "upsert_draft",
                    "Create a draft or update by id with revision",
                    &["title", "content_md", "id", "revision"],
                    &["title", "content_md"],
                );
            }
            if self.publish && has("posts:publish") {
                add(
                    "publish_post",
                    "Publish a specific draft version",
                    &["id", "revision"],
                    &["id", "revision"],
                );
            }
        }
        if self.delete && has("posts:delete") {
            add("delete_post", "Move an article to trash", &["id"], &["id"]);
        }
        if has("media:read") {
            add("list_media", "List media assets", &[], &[]);
            if self.workspace.is_some() && has("media:write") {
                add(
                    "upload_media",
                    "Upload a workspace image by relative path",
                    &["path"],
                    &["path"],
                );
            }
        }
        tools
    }
    async fn call(&self, name: &str, args: &Value) -> Result<Value> {
        ensure!(self.tools().iter().any(|t| t.name == name), "tool disabled");
        let api = &self.api;
        let string = |key: &str| args[key].as_str().context("missing string argument");
        let id = || string("id");
        let revision = args["revision"].as_i64();
        match name {
            "list_posts" => api.get("posts?content_type=post").await,
            "get_post" => api.post(id()?).await,
            "diff_post" => {
                let remote = api.post(id()?).await?;
                Ok(
                    json!({"revision":remote["revision"],"changed":remote["content_md"]!=string("content_md")?,"remote":remote["content_md"]}),
                )
            }
            "list_taxonomies" => {
                let categories =
                    send(api.client.get(format!("{}/api/v1/categories", api.url))).await?;
                let tags = send(api.client.get(format!("{}/api/v1/tags", api.url))).await?;
                Ok(json!({"categories":categories,"tags":tags}))
            }
            "list_media" => api.get("media").await,
            "get_preview_url" => api.preview(id()?).await,
            "upload_media" => {
                let path = Path::new(string("path")?);
                ensure!(path.is_relative(), "relative path required");
                let file =
                    sync::local(self.workspace.as_ref().context("workspace required")?, path)
                        .await?;
                ensure!(
                    matches!(
                        file.extension().and_then(|s| s.to_str()),
                        Some("png" | "jpg" | "jpeg" | "webp" | "gif")
                    ),
                    "expected an image"
                );
                api.upload(&file).await
            }
            "upsert_draft" => {
                let target = if args.get("id").is_some() {
                    Some(id()?)
                } else {
                    None
                };
                if let Some(id) = target {
                    let post = api.post(id).await?;
                    ensure!(
                        post["status"] == "draft"
                            && post["revision"].as_i64() == revision
                            && post["content_type"] == "post"
                            && post["content_document"].is_null(),
                        "expected Markdown draft"
                    );
                }
                api.write(target,revision,json!({"title":string("title")?,"content_md":string("content_md")?,"status":"draft"}),None).await
            }
            "publish_post" => {
                api.write(Some(id()?), revision, json!({"status":"published"}), None)
                    .await
            }
            "delete_post" => {
                send(
                    api.client
                        .delete(api.admin(&format!("posts/{}", safe_id(id()?)?))),
                )
                .await
            }
            _ => bail!("unknown tool"),
        }
    }
}
impl ServerHandler for Agent {
    fn get_info(&self) -> ServerInfo {
        ServerInfo {
            capabilities: ServerCapabilities::builder().enable_tools().build(),
            ..Default::default()
        }
    }
    fn list_tools(
        &self,
        _request: Option<PaginatedRequestParams>,
        _context: RequestContext<RoleServer>,
    ) -> impl Future<Output = Result<ListToolsResult, ErrorData>> + Send + '_ {
        std::future::ready(Ok(ListToolsResult {
            tools: self.tools(),
            ..Default::default()
        }))
    }
    async fn call_tool(
        &self,
        request: CallToolRequestParams,
        _context: RequestContext<RoleServer>,
    ) -> Result<CallToolResult, ErrorData> {
        let args = Value::Object(request.arguments.unwrap_or_default());
        Ok(match self.call(&request.name, &args).await {
            Ok(value) => CallToolResult::success(vec![Content::text(value.to_string())]),
            Err(e) => CallToolResult::error(vec![Content::text(e.to_string())]),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn mutation_tools_require_both_local_and_remote_grants() {
        for flags in [false, true] {
            for authorized in [false, true] {
                let mut scopes = vec![String::from("posts:drafts")];
                if authorized {
                    scopes.extend([String::from("posts:publish"), String::from("posts:delete")]);
                }
                let agent = Agent {
                    api: Api {
                        client: reqwest::Client::new(),
                        url: String::new(),
                        site: String::new(),
                        scopes,
                    },
                    publish: flags,
                    delete: flags,
                    workspace: None,
                };
                let tools = agent.tools();
                for name in ["publish_post", "delete_post"] {
                    assert_eq!(tools.iter().any(|t| t.name == name), flags && authorized);
                }
                assert!(
                    !tools
                        .iter()
                        .any(|t| t.name == "upload_media" || t.name == "upsert_draft")
                );
            }
        }
    }
}
