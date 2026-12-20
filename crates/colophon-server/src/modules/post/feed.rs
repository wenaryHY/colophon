use crate::modules::seo::xml::{escape, timestamp};
use chrono::{SecondsFormat, Utc};
use std::fmt::Write;
use std::sync::Arc;

use axum::{
    extract::State,
    http::{HeaderMap, StatusCode, header},
    response::{IntoResponse, Redirect},
};

use crate::{
    modules::{
        post::{post_types::ContentType, repository as post_repository},
        seo::sitemap::infer_site_url_from_host_header,
        setting::repository as setting_repository,
    },
    state::AppState,
};

/// GET /rss.xml — 生成 Atom 1.0 feed。
/// 查询最近 20 篇公开文章，返回 Atom 格式 XML。
pub async fn render_atom_feed(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
) -> impl IntoResponse {
    match generate_atom_feed_xml(&state, &headers).await {
        Ok(xml) => (
            [
                (header::CONTENT_TYPE, "application/atom+xml; charset=utf-8"),
                (header::CACHE_CONTROL, "max-age=3600, s-maxage=3600"),
            ],
            xml,
        )
            .into_response(),
        Err(_) => (
            StatusCode::INTERNAL_SERVER_ERROR,
            [(header::CONTENT_TYPE, "text/plain; charset=utf-8")],
            "Could not load the feed",
        )
            .into_response(),
    }
}

/// 生成 Atom feed XML 字符串（与 handler 分离，方便测试）。
async fn generate_atom_feed_xml(state: &AppState, headers: &HeaderMap) -> Result<String, String> {
    let posts = post_repository::list_recent_public_posts(&state.pool, 20)
        .await
        .map_err(|e| format!("Failed to fetch posts: {e}"))?;

    let site_url = {
        let cached = state.site_url.read().await.clone();
        let trimmed = cached.trim_end_matches('/');
        if trimmed.is_empty() {
            infer_site_url_from_host_header(headers)
        } else {
            trimmed.to_string()
        }
    };

    let site_title = setting_repository::get_string(&state.pool, "site_title", "Colophon")
        .await
        .unwrap_or_else(|_| "Colophon".to_string());

    let mut entries = String::new();
    let mut latest = None;
    for post in &posts {
        let path_prefix = if post.content_type == ContentType::Page {
            "pages"
        } else {
            "posts"
        };
        let post_url = format!("{}/{}/{}", site_url, path_prefix, post.slug);
        let published = post
            .published_at
            .as_deref()
            .and_then(timestamp)
            .or_else(|| timestamp(&post.created_at))
            .or_else(|| timestamp(&post.updated_at))
            .unwrap_or_default();
        let updated = timestamp(&post.updated_at)
            .unwrap_or(published)
            .max(published);
        latest = latest.max(Some(updated));
        let content = post
            .excerpt
            .as_deref()
            .filter(|s| !s.trim().is_empty())
            .unwrap_or(&post.title);
        let author = escape(&post.author_display_name);

        let _ = write!(
            entries,
            r#"  <entry>
    <title>{title}</title>
    <link href="{url}" />
    <id>{url}</id>
    <published>{published}</published>
    <updated>{updated}</updated>
    <author><name>{author}</name></author>
    <content type="text">{content}</content>
  </entry>
"#,
            title = escape(&post.title),
            url = escape(&post_url),
            published = published.to_rfc3339_opts(SecondsFormat::Secs, true),
            updated = updated.to_rfc3339_opts(SecondsFormat::Secs, true),
            content = escape(content),
        );
    }

    let feed_updated = latest
        .unwrap_or_else(Utc::now)
        .to_rfc3339_opts(SecondsFormat::Secs, true);
    let site_title = escape(&site_title);
    let site_url = escape(&site_url);

    let xml = format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<feed xmlns="http://www.w3.org/2005/Atom">
  <title>{site_title}</title>
  <link href="{site_url}" />
  <link href="{site_url}/rss.xml" rel="self" />
  <id>{site_url}/</id>
  <updated>{feed_updated}</updated>
{entries}
</feed>"#
    );

    Ok(xml)
}

/// GET /feed → /rss.xml 308 永久重定向。
pub async fn redirect_feed_to_rss() -> Redirect {
    Redirect::permanent("/rss.xml")
}
