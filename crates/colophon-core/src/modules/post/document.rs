use std::{collections::BTreeMap, fmt::Write};

use serde::{Deserialize, Serialize};
use serde_json::Value;
use utoipa::ToSchema;

use crate::shared::error::{AppError, AppResult};

const MAX_DEPTH: usize = 32;
const MAX_NODES: usize = 4000;
const MAX_DOCUMENT_BYTES: usize = 1_048_576;

#[derive(Clone, Debug, Deserialize, Serialize, ToSchema)]
pub struct ArticleDocument {
    pub version: u16,
    pub root: DocumentNode,
}

#[derive(Clone, Debug, Deserialize, Serialize, ToSchema)]
pub struct DocumentNode {
    #[serde(rename = "type")]
    pub kind: String,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub attrs: BTreeMap<String, Value>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[schema(no_recursion)]
    pub content: Vec<Self>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub marks: Vec<DocumentMark>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub text: Option<String>,
}

#[derive(Clone, Debug, Deserialize, Serialize, ToSchema)]
pub struct DocumentMark {
    #[serde(rename = "type")]
    pub kind: String,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub attrs: BTreeMap<String, Value>,
}

#[derive(Default)]
pub struct RenderedDocument {
    pub html: String,
    pub text: String,
    nodes: usize,
}

fn invalid_document(message: impl Into<String>) -> AppError {
    AppError::BadRequest(message.into())
}

fn escape(value: &str) -> String {
    value
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&#39;")
}

fn safe_url(value: &str) -> AppResult<String> {
    let clean = !value
        .chars()
        .any(|character| character.is_control() || character.is_whitespace())
        && !value.contains('\\')
        && !value.is_empty();
    let relative = (value.starts_with('/') && !value.starts_with("//")) || value.starts_with('#');
    let absolute = url::Url::parse(value)
        .is_ok_and(|url| matches!(url.scheme(), "http" | "https") && url.host_str().is_some());
    if clean && (relative || absolute) {
        Ok(escape(value))
    } else {
        Err(invalid_document("Invalid article link or image URL"))
    }
}

fn get_text<'a>(attrs: &'a BTreeMap<String, Value>, attribute: &str) -> &'a str {
    attrs
        .get(attribute)
        .and_then(Value::as_str)
        .unwrap_or_default()
}

fn wrap_tag(html: &mut String, tag: &str, close: bool) {
    html.push('<');
    if close {
        html.push('/');
    }
    html.push_str(tag);
    html.push('>');
}

impl RenderedDocument {
    fn text(&mut self, value: &str) {
        self.html.push_str(&escape(value));
        self.text.push_str(value);
    }

    fn block_text(&mut self, tag: &str, value: &str) {
        wrap_tag(&mut self.html, tag, false);
        self.text(value);
        self.text.push('\n');
        wrap_tag(&mut self.html, tag, true);
    }

    fn link(&mut self, href: &str, label: &str) -> AppResult<()> {
        let href = safe_url(href)?;
        let _ = write!(self.html, "<a href=\"{href}\">");
        self.text(label);
        self.html.push_str("</a>");
        self.text.push('\n');
        Ok(())
    }

    fn image(&mut self, src: &str, alt: &str) -> AppResult<()> {
        let src = safe_url(src)?;
        let alt_html = escape(alt);
        let _ = write!(self.html, "<img src=\"{src}\" alt=\"{alt_html}\">");
        self.text.push_str(alt);
        self.text.push('\n');
        Ok(())
    }

    fn marked_text(&mut self, node: &DocumentNode) -> AppResult<()> {
        let mut closing = Vec::with_capacity(node.marks.len());
        for mark in &node.marks {
            let tag = match mark.kind.as_str() {
                "bold" => "strong",
                "italic" => "em",
                "strike" => "s",
                "underline" => "u",
                "code" => "code",
                "textStyle" => "span",
                "highlight" => "mark",
                "link" => {
                    let url = safe_url(get_text(&mark.attrs, "href"))?;
                    let _ = write!(self.html, "<a href=\"{url}\">");
                    closing.push("a");
                    continue;
                }
                kind => return Err(invalid_document(format!("Unsupported text mark: {kind}"))),
            };
            wrap_tag(&mut self.html, tag, false);
            closing.push(tag);
        }
        self.text(node.text.as_deref().unwrap_or_default());
        for tag in closing.into_iter().rev() {
            wrap_tag(&mut self.html, tag, true);
        }
        Ok(())
    }

    fn card(&mut self, node: &DocumentNode) -> AppResult<()> {
        let (class, tag) = match node.kind.as_str() {
            "callout" => ("article-callout", "aside"),
            "gallery" => ("article-gallery", "figure"),
            "columns" => ("article-columns", "div"),
            "actionButton" => ("article-button", "p"),
            "articleCard" => ("article-card", "aside"),
            _ => {
                return Err(invalid_document(format!(
                    "Unsupported article node: {}",
                    node.kind
                )));
            }
        };
        let _ = write!(self.html, "<{tag} class=\"{class}\">");
        match node.kind.as_str() {
            "callout" => {
                self.block_text("strong", get_text(&node.attrs, "title"));
                self.block_text("p", get_text(&node.attrs, "text"));
            }
            "gallery" => {
                let images = node
                    .attrs
                    .get("images")
                    .and_then(Value::as_array)
                    .filter(|images| (1..=12).contains(&images.len()))
                    .ok_or_else(|| invalid_document("A gallery must contain 1 to 12 images"))?;
                for image in images {
                    self.image(
                        image.get("src").and_then(Value::as_str).unwrap_or_default(),
                        image.get("alt").and_then(Value::as_str).unwrap_or_default(),
                    )?;
                }
            }
            "columns" => {
                self.block_text("p", get_text(&node.attrs, "left"));
                self.block_text("p", get_text(&node.attrs, "right"));
            }
            "actionButton" => self.link(
                get_text(&node.attrs, "href"),
                get_text(&node.attrs, "label"),
            )?,
            "articleCard" => {
                let href = get_text(&node.attrs, "href");
                if !href.starts_with("/posts/") {
                    return Err(invalid_document(
                        "Article cards must link to a local article",
                    ));
                }
                self.link(href, get_text(&node.attrs, "title"))?;
                self.block_text("p", get_text(&node.attrs, "description"));
            }
            _ => unreachable!("card kind matched above"),
        }
        wrap_tag(&mut self.html, tag, true);
        Ok(())
    }

    fn node(&mut self, node: &DocumentNode, depth: usize) -> AppResult<()> {
        self.nodes += 1;
        if depth > MAX_DEPTH || self.nodes > MAX_NODES {
            return Err(invalid_document(
                "Article document exceeds the node or depth limit",
            ));
        }
        let tag = match node.kind.as_str() {
            "paragraph" => "p",
            "blockquote" => "blockquote",
            "bulletList" | "taskList" => "ul",
            "orderedList" => "ol",
            "listItem" | "taskItem" => "li",
            "heading" => match node.attrs.get("level").and_then(Value::as_u64) {
                Some(1) => "h1",
                Some(3) => "h3",
                Some(4) => "h4",
                _ => "h2",
            },
            "codeBlock" => {
                self.html.push_str("<pre><code>");
                self.children(node, depth)?;
                self.html.push_str("</code></pre>");
                self.text.push('\n');
                return Ok(());
            }
            "hardBreak" | "horizontalRule" => {
                wrap_tag(
                    &mut self.html,
                    if node.kind == "hardBreak" { "br" } else { "hr" },
                    false,
                );
                self.text.push('\n');
                return Ok(());
            }
            "video" => {
                let src = safe_url(get_text(&node.attrs, "src"))?;
                let _ = write!(
                    self.html,
                    r#"<video controls playsinline preload="metadata" src="{src}"></video>"#
                );
                return Ok(());
            }
            "image" => {
                return self.image(get_text(&node.attrs, "src"), get_text(&node.attrs, "alt"));
            }
            "text" => return self.marked_text(node),
            _ => return self.card(node),
        };
        wrap_tag(&mut self.html, tag, false);
        self.children(node, depth)?;
        wrap_tag(&mut self.html, tag, true);
        self.text.push('\n');
        Ok(())
    }

    fn children(&mut self, node: &DocumentNode, depth: usize) -> AppResult<()> {
        for child in &node.content {
            self.node(child, depth + 1)?;
        }
        Ok(())
    }
}

/// Render supported Tiptap nodes to safe HTML and plaintext for search.
pub fn render_document(document: &ArticleDocument) -> AppResult<RenderedDocument> {
    if document.version != 1 || document.root.kind != "doc" {
        return Err(invalid_document("Unsupported article document format"));
    }
    let serialized =
        serde_json::to_vec(document).map_err(|error| AppError::Anyhow(error.into()))?;
    if serialized.len() > MAX_DOCUMENT_BYTES {
        return Err(invalid_document("Article document exceeds the 1 MB limit"));
    }
    let mut result = RenderedDocument::default();
    result.children(&document.root, 0)?;
    let mut sanitizer = ammonia::Builder::default();
    crate::shared::content::content::allow_video(&mut sanitizer);
    sanitizer.add_tags(&["aside", "figure", "mark"]);
    sanitizer.add_allowed_classes("aside", &["article-callout", "article-card"]);
    sanitizer.add_allowed_classes("figure", &["article-gallery"]);
    sanitizer.add_allowed_classes("div", &["article-columns"]);
    sanitizer.add_allowed_classes("p", &["article-button"]);
    result.html = sanitizer.clean(&result.html).to_string();
    Ok(result)
}

pub async fn load_document(pool: &sqlx::SqlitePool, id: &str) -> AppResult<Option<String>> {
    let document = sqlx::query_scalar("SELECT content_document FROM posts WHERE id = ?")
        .bind(id)
        .fetch_one(pool)
        .await?;
    Ok(document)
}

pub async fn render_for_storage(
    document: ArticleDocument,
) -> AppResult<(RenderedDocument, String)> {
    tokio::task::spawn_blocking(move || {
        let rendered = render_document(&document)?;
        let serialized =
            serde_json::to_string(&document).map_err(|error| AppError::Anyhow(error.into()))?;
        Ok((rendered, serialized))
    })
    .await
    .map_err(|error| AppError::Anyhow(error.into()))?
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn renders_article_cards_without_trusting_html_or_unsafe_urls() {
        let value = json!({
            "version": 1,
            "root": {"type": "doc", "content": [
                {"type": "paragraph", "content": [{"type": "text", "text": "Intro", "marks": [{"type": "bold"}]}]},
                {"type": "callout", "attrs": {"title": "Note", "text": "<b>literal</b>"}},
                {"type": "gallery", "attrs": {"images": [{"src": "/uploads/media-1", "alt": "A photo"}]}},
                {"type": "columns", "attrs": {"left": "First", "right": "Second"}},
                {"type": "actionButton", "attrs": {"label": "Visit", "href": "https://example.org"}},
                {"type": "articleCard", "attrs": {"title": "Previous article", "href": "/posts/previous"}}
            ]}
        });
        let document: ArticleDocument = serde_json::from_value(value.clone()).unwrap();
        let rendered = render_document(&document).unwrap();
        for output in [
            "<strong>Intro</strong>",
            "&lt;b&gt;literal&lt;/b&gt;",
            "/uploads/media-1",
            "Second",
            "https://example.org",
            "/posts/previous",
        ] {
            assert!(rendered.html.contains(output), "missing {output}");
        }
        assert!(rendered.text.contains("Previous article"));

        let mut invalid = value;
        invalid["root"]["content"][4]["attrs"]["href"] = json!("javascript:alert(0)");
        let invalid = serde_json::from_value(invalid).unwrap();
        assert!(render_document(&invalid).is_err());
    }
}
