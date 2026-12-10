use std::sync::Arc;

use axum::{
    Extension,
    extract::{Path, Query, State},
    http::HeaderMap,
    response::Response,
};

use super::{
    build_request_template_env, render_404_page, render_template_html, resolve_effective_site_url,
    select_template_or_index,
};
use crate::{
    modules::theme::{context::TemplateContext, dto::ArchivePageQuery},
    shared::error::{AppError, AppResult},
    state::AppState,
};

/// 作者归档页：/author/{username}
pub async fn render_author_archive(
    State(state): State<Arc<AppState>>,
    Extension(csp_nonce): Extension<crate::shared::security::CspNonce>,
    headers: HeaderMap,
    auth: Option<crate::shared::auth::AuthUser>,
    Path(username): Path<String>,
    Query(query): Query<ArchivePageQuery>,
) -> AppResult<Response> {
    let client_request_id =
        crate::shared::request_id::extract_or_generate_client_request_id(&headers);
    tracing::info!(
        module = "theme",
        event = "render_author_archive",
        client_request_id = %client_request_id,
        username = %username,
        authenticated = auth.is_some(),
        "rendering author archive page"
    );

    let author =
        match crate::modules::user::repository::find_public_by_username(&state.pool, &username)
            .await
        {
            Ok(Some(a)) => a,
            Ok(None) => {
                tracing::warn!(
                    module = "theme",
                    event = "render_author_archive_not_found",
                    username = %username,
                    "author not found"
                );
                return Ok(render_404_page(&state, &headers, &csp_nonce.0).await);
            }
            Err(e) => {
                tracing::error!(
                    module = "theme",
                    event = "author_query_error",
                    username = %username,
                    error = %e,
                    "database error when querying author"
                );
                return Ok(render_404_page(&state, &headers, &csp_nonce.0).await);
            }
        };

    let page = query.page;
    let page_size = 20u32;

    let posts = crate::modules::post::repository::list_posts_by_author_username(
        &state.pool,
        &username,
        page,
        page_size,
    )
    .await
    .map_err(|e| AppError::Anyhow(anyhow::anyhow!("Database error: {}", e)))?;

    let total =
        crate::modules::post::repository::count_posts_by_author_username(&state.pool, &username)
            .await
            .map_err(|e| AppError::Anyhow(anyhow::anyhow!("Database error: {}", e)))?;

    let total_pages = ((total as f64) / (page_size as f64)).ceil() as u32;

    let ctx = match TemplateContext::load(&state).await {
        Ok(c) => c,
        Err(e) => {
            tracing::error!(
                module = "theme",
                event = "author_archive_template_context_load_failed",
                username = %username,
                error = %e,
                "failed to load template context"
            );
            return Ok(render_404_page(&state, &headers, &csp_nonce.0).await);
        }
    };

    let mut fallback = String::new();
    let effective_site_url = resolve_effective_site_url(&ctx, &headers, &mut fallback);

    let page_title = format!("{} - 作者归档 | {}", author.display_name, ctx.site_title);
    let fallback_bio = format!("{} 发布的文章，共 {} 篇", author.display_name, total);
    let description = author.bio.as_deref().unwrap_or(&fallback_bio);
    let seo_meta = crate::modules::seo::meta::build_home_meta(
        &page_title,
        description,
        effective_site_url,
        "",
        "",
    );
    let json_ld =
        crate::modules::seo::meta::build_home_json_ld(&page_title, description, effective_site_url);

    let env = build_request_template_env(&state, &ctx, &headers, &csp_nonce.0).await?;
    let template_name = select_template_or_index(&env, "author.html", "author_template_not_found");

    render_template_html(
        &env,
        template_name,
        minijinja::context! {
            author => author,
            posts => posts,
            page => page,
            page_size => page_size,
            total => total,
            total_pages => total_pages,
            seo_meta => seo_meta,
            json_ld => json_ld,
            current_user => auth,
        },
    )
}
