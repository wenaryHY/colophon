pub mod archive;
pub mod assets;
pub mod home;
pub mod post;
pub mod search;
pub mod taxonomy;
mod video;

use std::sync::Arc;

use axum::{
    Extension,
    extract::State,
    http::{HeaderMap, StatusCode},
    response::{Html, IntoResponse, Response},
};

use crate::{
    modules::theme::{context::TemplateContext, engine},
    shared::error::{AppError, AppResult},
    state::AppState,
};

pub use archive::render_author_archive;
pub use assets::{
    serve_active_static, serve_global_static, serve_plugin_static, serve_upload_static,
};
pub use home::render_home;
pub use post::render_post;
pub use search::{SearchPageQuery, render_search};
pub use taxonomy::{
    render_categories_list, render_category_archive, render_tag_archive, render_tags_list,
};

pub(super) fn calculate_total_pages(total: i64, page_size: u32) -> u32 {
    let total_u64 = u64::try_from(total.max(0)).unwrap_or(0);
    let per_page = u64::from(page_size.max(1));
    u32::try_from(total_u64.div_ceil(per_page)).unwrap_or(u32::MAX)
}

pub(super) fn resolve_effective_site_url<'a>(
    ctx: &'a TemplateContext,
    headers: &HeaderMap,
    fallback: &'a mut String,
) -> &'a str {
    if ctx.site_url.trim().is_empty() {
        *fallback = crate::modules::seo::infer_site_url_from_host_header(headers);
        fallback.as_str()
    } else {
        ctx.site_url.as_str()
    }
}

pub(super) async fn build_request_template_env(
    state: &AppState,
    ctx: &TemplateContext,
    headers: &HeaderMap,
    csp_nonce: &str,
) -> AppResult<minijinja::Environment<'static>> {
    let plugin_guard = state.plugin_manager.read().await;
    let current_lang = crate::infra::i18n_middleware::resolve_language_from_headers(headers);
    let mut env = engine::build_template_engine(
        ctx,
        &state.theme_dir,
        &plugin_guard,
        &state.template_env_cache,
        &state.asset_manifest,
        Some(&current_lang),
    )
    .await?;
    env.add_global("csp_nonce", minijinja::Value::from(csp_nonce));
    Ok(env)
}

pub(super) fn select_template_or_index(
    env: &minijinja::Environment<'_>,
    preferred: &str,
    event_name: &str,
) -> &'static str {
    if env.get_template(preferred).is_ok() {
        // Return static name matching preferred or fallback
        match preferred {
            "tags.html" => "tags.html",
            "categories.html" => "categories.html",
            "search.html" => "search.html",
            "author.html" => "author.html",
            "tag.html" => "tag.html",
            "category.html" => "category.html",
            _ => "index.html",
        }
    } else {
        tracing::warn!(
            module = "theme",
            event = %event_name,
            "{} not found, falling back to index.html",
            preferred
        );
        "index.html"
    }
}

pub(super) fn render_template_html(
    env: &minijinja::Environment<'_>,
    template_name: &str,
    context: minijinja::Value,
) -> AppResult<Response> {
    let tmpl = env
        .get_template(template_name)
        .map_err(|e| AppError::Anyhow(anyhow::anyhow!("Template error: {e}")))?;
    let rendered = tmpl
        .render(context)
        .map_err(|e| AppError::Anyhow(anyhow::anyhow!("Render error: {e}")))?;
    let mut response = Html(rendered).into_response();
    crate::shared::security::mark_response_security_profile(
        &mut response,
        crate::shared::security::SECURITY_PROFILE_THEME_HTML,
    );
    Ok(response)
}

/// Cookie 政策页面：/cookie-policy
pub async fn render_cookie_policy(
    State(state): State<Arc<AppState>>,
    Extension(csp_nonce): Extension<crate::shared::security::CspNonce>,
    headers: HeaderMap,
) -> AppResult<Response> {
    let client_request_id =
        crate::shared::request_id::extract_or_generate_client_request_id(&headers);
    tracing::info!(
        module = "theme",
        event = "render_cookie_policy",
        client_request_id = %client_request_id,
        "rendering cookie policy page"
    );

    let ctx = TemplateContext::load(&state).await?;
    let env = build_request_template_env(&state, &ctx, &headers, &csp_nonce.0).await?;
    render_template_html(&env, "cookie-policy.html", minijinja::context! {})
}

/// catch-all 回退路由：未匹配到任何路径时渲染 404 页面
pub async fn fallback_404(
    uri: axum::http::Uri,
    State(state): State<Arc<AppState>>,
    Extension(csp_nonce): Extension<crate::shared::security::CspNonce>,
    headers: HeaderMap,
) -> Response {
    if uri.path() == "/api/v1" || uri.path().starts_with("/api/v1/") {
        return AppError::NotFound("API route not found".into()).into_response();
    }
    render_404_page(&state, &headers, &csp_nonce.0).await
}

/// 渲染 404 错误页面
pub(super) async fn render_404_page(
    state: &Arc<AppState>,
    headers: &HeaderMap,
    csp_nonce: &str,
) -> Response {
    match try_render_error_template(state, headers, "404.html", csp_nonce).await {
        Ok(html) => {
            let mut response = (StatusCode::NOT_FOUND, Html(html)).into_response();
            crate::shared::security::mark_response_security_profile(
                &mut response,
                crate::shared::security::SECURITY_PROFILE_THEME_HTML,
            );
            response
        }
        Err(e) => {
            tracing::error!(
                module = "theme",
                event = "render_404_template_failed",
                error = %e,
                "Failed to render 404.html, falling back to plain text"
            );
            (StatusCode::NOT_FOUND, "404 - 页面未找到").into_response()
        }
    }
}

async fn try_render_error_template(
    state: &Arc<AppState>,
    headers: &HeaderMap,
    template_name: &str,
    csp_nonce: &str,
) -> AppResult<String> {
    let ctx = TemplateContext::load(state).await?;
    let env = build_request_template_env(state, &ctx, headers, csp_nonce).await?;

    let tmpl = env
        .get_template(template_name)
        .map_err(|e| AppError::Anyhow(anyhow::anyhow!("Template error: {e}")))?;

    let rendered = tmpl
        .render(minijinja::context! {})
        .map_err(|e| AppError::Anyhow(anyhow::anyhow!("Render error: {e}")))?;

    Ok(rendered)
}
