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

    let recent_posts =
        crate::modules::post::repository::list_public_posts(&state.pool, None, 20, 0)
            .await
            .unwrap_or_default();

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
    render_template_html(
        &env,
        "index.html",
        minijinja::context!(
            seo_meta => seo_meta,
            json_ld => json_ld,
            current_user => auth,
            posts => recent_posts,
            sections_html => sections_html
        ),
    )
}
