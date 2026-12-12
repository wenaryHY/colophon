use std::sync::Arc;

use axum::{
    Extension,
    extract::{Path, State},
    http::HeaderMap,
    response::{IntoResponse, Redirect, Response},
};

use super::{
    build_request_template_env, render_404_page, render_template_html, resolve_effective_site_url,
};
use crate::{
    modules::plugin::hook::{HookContext, HookData, PostBeforeRenderData},
    modules::post::post_types::ContentType,
    modules::theme::context::TemplateContext,
    shared::error::AppResult,
    state::AppState,
};

async fn collect_post_before_render_extra(
    state: &AppState,
    p: &crate::modules::post::domain::PublicPostDetail,
) -> std::collections::HashMap<String, serde_json::Value> {
    let hook_registry = state.plugin_manager.read().await.hook_registry().clone();
    let mut render_ctx = HookContext {
        hook_name: "post.before_render".into(),
        data: HookData::PostBeforeRender(PostBeforeRenderData {
            post_id: p.id.clone(),
            title: p.title.clone(),
            slug: p.slug.clone(),
            content_html: p.content_html.clone(),
            extra: std::collections::HashMap::new(),
        }),
    };
    hook_registry
        .dispatch_filter_best_effort("post.before_render", &mut render_ctx)
        .await;
    if let HookData::PostBeforeRender(ref data) = render_ctx.data {
        data.extra.clone()
    } else {
        std::collections::HashMap::new()
    }
}

pub async fn render_post(
    State(state): State<Arc<AppState>>,
    Extension(csp_nonce): Extension<crate::shared::security::CspNonce>,
    headers: HeaderMap,
    auth: Option<crate::shared::auth::AuthUser>,
    Path(slug): Path<String>,
) -> AppResult<Response> {
    let client_request_id =
        crate::shared::request_id::extract_or_generate_client_request_id(&headers);
    tracing::info!(
        module = "theme",
        event = "render_post",
        client_request_id = %client_request_id,
        slug = %slug,
        authenticated = auth.is_some(),
        "rendering public post"
    );

    let page_info = crate::modules::post::repository::get_page_by_slug(&state.pool, &slug).await?;
    if let Some(ref p) = page_info
        && p.content_type == ContentType::Page
        && matches!(p.page_render_mode.as_str(), "custom_html" | "sections")
    {
        tracing::info!(
            module = "theme",
            event = "redirect_page_to_custom",
            slug = %slug,
            "redirecting /posts/{} to /pages/{}", slug, slug
        );
        return Ok(Redirect::temporary(&format!("/pages/{slug}")).into_response());
    }

    let post =
        crate::modules::post::repository::get_public_post_by_slug(&state.pool, &slug).await?;
    let Some(p) = post else {
        tracing::warn!(
            module = "theme",
            event = "render_post_not_found",
            client_request_id = %client_request_id,
            slug = %slug,
            "public post not found"
        );
        return Ok(render_404_page(&state, &headers, &csp_nonce.0).await);
    };

    let ctx = TemplateContext::load(&state).await?;
    let mut fallback = String::new();
    let effective_site_url = resolve_effective_site_url(&ctx, &headers, &mut fallback);
    let plugin_extra = collect_post_before_render_extra(&state, &p).await;

    let cover_url = cover_image(&state.pool, p.cover_media_id.as_deref()).await?;
    let og_image = cover_url
        .as_ref()
        .map(|url| format!("{effective_site_url}{url}"))
        .unwrap_or_default();

    let seo_meta = crate::modules::seo::meta::build_post_meta_with_content_type(
        &ctx.site_title,
        effective_site_url,
        &p.title,
        &p.slug,
        p.excerpt.as_deref(),
        &p.content_html,
        "",
        &og_image,
        p.content_type,
    );

    let json_ld = crate::modules::seo::meta::build_post_json_ld_with_content_type(
        &ctx.site_title,
        effective_site_url,
        &p.title,
        &p.slug,
        p.excerpt.as_deref().unwrap_or(""),
        &p.author_display_name,
        p.published_at.as_deref(),
        &p.updated_at,
        p.content_type,
    );

    let comments = crate::modules::comment::repository::list_approved_for_post(&state.pool, &p.id)
        .await
        .unwrap_or_default();

    let ReaderData {
        related,
        older,
        newer,
    } = reader_data(&state.pool, &ctx, &p).await?;
    let post_tags = related.get(&p.id).and_then(|item| item.get("tags"));
    let env = build_request_template_env(&state, &ctx, &headers, &csp_nonce.0).await?;
    render_template_html(
        &env,
        "post.html",
        minijinja::context! {
            post => p,
            post_tags => post_tags,
            related => related,
            older => older,
            newer => newer,
            seo_meta => seo_meta,
            json_ld => json_ld,
            image => og_image,
            cover_url => cover_url,
            comments => comments,
            current_user => auth,
            plugins => plugin_extra,
        },
    )
}

async fn neighbours(
    pool: &sqlx::SqlitePool,
    id: &str,
) -> AppResult<(Option<serde_json::Value>, Option<serde_json::Value>)> {
    let links = sqlx::query_as::<_, (i64, String, String)>(
        "WITH current AS (SELECT coalesce(published_at,created_at) AS stamp FROM posts WHERE id = ?1)
         SELECT * FROM (
            SELECT 0, slug, title FROM posts
            WHERE status='published' AND visibility='public' AND deleted_at IS NULL AND content_type='post'
              AND (coalesce(published_at,created_at),id) < ((SELECT stamp FROM current),?1)
            ORDER BY coalesce(published_at,created_at) DESC,id DESC LIMIT 1
         ) UNION ALL SELECT * FROM (
            SELECT 1, slug, title FROM posts
            WHERE status='published' AND visibility='public' AND deleted_at IS NULL AND content_type='post'
              AND (coalesce(published_at,created_at),id) > ((SELECT stamp FROM current),?1)
            ORDER BY coalesce(published_at,created_at),id LIMIT 1
         )",
    )
    .bind(id)
    .fetch_all(pool)
    .await?;
    let mut result = (None, None);
    for (direction, slug, title) in links {
        let link = Some(serde_json::json!({"slug":slug,"title":title}));
        if direction == 0 {
            result.0 = link;
        } else {
            result.1 = link;
        }
    }
    Ok(result)
}

async fn cover_image(pool: &sqlx::SqlitePool, id: Option<&str>) -> AppResult<Option<String>> {
    let Some(id) = id else { return Ok(None) };
    Ok(crate::modules::media::repository::get_media(pool, id)
        .await?
        .filter(|item| item.kind == "image")
        .map(|item| item.public_url))
}

#[derive(Default)]
struct ReaderData {
    related: std::collections::HashMap<String, serde_json::Value>,
    older: Option<serde_json::Value>,
    newer: Option<serde_json::Value>,
}

async fn reader_data(
    pool: &sqlx::SqlitePool,
    ctx: &TemplateContext,
    post: &crate::modules::post::domain::PublicPostDetail,
) -> AppResult<ReaderData> {
    if ctx.active_theme != "default" {
        return Ok(ReaderData::default());
    }
    let mut ids = vec![post.id.as_str()];
    ids.extend(ctx.recent_posts.iter().take(5).map(|item| item.id.as_str()));
    let related = super::home::presentation(pool, &ids).await?;
    let (older, newer) = if post.content_type == ContentType::Post {
        neighbours(pool, &post.id).await?
    } else {
        (None, None)
    };
    Ok(ReaderData {
        related,
        older,
        newer,
    })
}
