use std::sync::Arc;

use axum::{Extension, extract::State, http::HeaderMap, response::Response};

use super::{build_request_template_env, render_template_html, resolve_effective_site_url};
use crate::modules::theme::{
    handler::sections::render_layout,
    sections::{layout::load_home_layout, load_section_schema},
};
use crate::{modules::theme::context::TemplateContext, shared::error::AppResult, state::AppState};

pub async fn render_home(
    State(state): State<Arc<AppState>>,
    Extension(csp_nonce): Extension<crate::shared::security::CspNonce>,
    headers: HeaderMap,
    auth: Option<crate::shared::auth::AuthUser>,
    page: u32,
) -> AppResult<Response> {
    let client_request_id =
        crate::shared::request_id::extract_or_generate_client_request_id(&headers);
    tracing::info!(
        module = "theme",
        event = "render_home",
        client_request_id = %client_request_id,
        authenticated = auth.is_some(),
        "rendering home page"
    );
    let ctx = TemplateContext::load(&state).await?;

    let mut recent_posts = crate::modules::post::repository::list_public_posts(
        &state.pool,
        None,
        21,
        i64::from(page - 1) * 20,
    )
    .await?;
    let has_more = recent_posts.len() > 20;
    recent_posts.truncate(20);

    let mut fallback = String::new();
    let effective_site_url = resolve_effective_site_url(&ctx, &headers, &mut fallback);

    let seo_meta = crate::modules::seo::meta::build_home_meta(
        &ctx.site_title,
        &ctx.site_description,
        effective_site_url,
        "",
        "",
    );
    let json_ld = crate::modules::seo::meta::build_home_json_ld(
        &ctx.site_title,
        &ctx.site_description,
        effective_site_url,
    );

    let env = build_request_template_env(&state, &ctx, &headers, &csp_nonce.0).await?;
    let layout = load_home_layout(&state.pool).await?;
    let sections_html = if layout.enabled {
        let schema = load_section_schema(&state.theme_dir, &ctx.active_theme).await?;
        Some(render_layout(env.clone(), layout, schema).await?)
    } else {
        None
    };
    let ids: Vec<_> = recent_posts.iter().map(|p| p.id.as_str()).collect();
    let details = if ctx.active_theme == "default" && sections_html.is_none() {
        presentation(&state.pool, &ids).await?
    } else {
        std::collections::HashMap::new()
    };
    render_template_html(
        &env,
        "index.html",
        minijinja::context!(
            seo_meta => seo_meta,
            json_ld => json_ld,
            current_user => auth,
            posts => recent_posts,
            details => details,
            page => page,
            has_more => has_more,
            sections_html => sections_html
        ),
    )
}

/// Fetch covers and tags in one bounded query for all visible posts.
pub(super) async fn presentation(
    pool: &sqlx::SqlitePool,
    ids: &[&str],
) -> AppResult<std::collections::HashMap<String, serde_json::Value>> {
    let mut result = std::collections::HashMap::new();
    if ids.is_empty() {
        return Ok(result);
    }
    let rows = sqlx::query_as::<_, (String, Option<String>, Option<String>, Option<String>)>(
        "SELECT p.id, m.public_url, t.name, t.slug
         FROM posts p
         LEFT JOIN media m ON m.id = p.cover_media_id AND m.kind = 'image' AND m.deleted_at IS NULL
         LEFT JOIN post_tags pt ON pt.post_id = p.id
         LEFT JOIN tags t ON t.id = pt.tag_id AND t.deleted_at IS NULL
         WHERE p.id IN (SELECT value FROM json_each(?))
           AND p.status = 'published' AND p.visibility = 'public' AND p.deleted_at IS NULL
         ORDER BY t.name",
    )
    .bind(serde_json::json!(ids).to_string())
    .fetch_all(pool)
    .await?;
    for (id, cover, name, slug) in rows {
        let item = result
            .entry(id)
            .or_insert_with(|| serde_json::json!({"cover": cover, "tags": []}));
        if let (Some(tags), Some(name), Some(slug)) = (item["tags"].as_array_mut(), name, slug) {
            tags.push(serde_json::json!({"name": name, "slug": slug}));
        }
    }
    Ok(result)
}
