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

/// 标签列表页：/tags
pub async fn render_tags_list(
    State(state): State<Arc<AppState>>,
    Extension(csp_nonce): Extension<crate::shared::security::CspNonce>,
    headers: HeaderMap,
    auth: Option<crate::shared::auth::AuthUser>,
) -> AppResult<Response> {
    let client_request_id =
        crate::shared::request_id::extract_or_generate_client_request_id(&headers);
    tracing::info!(
        module = "theme",
        event = "render_tags_list",
        client_request_id = %client_request_id,
        authenticated = auth.is_some(),
        "rendering tags list page"
    );

    let tags = crate::modules::tag::repository::get_all_tags_with_count(&state.pool)
        .await
        .map_err(|e| AppError::Anyhow(anyhow::anyhow!("Database error: {}", e)))?;

    let ctx = TemplateContext::load(&state).await?;
    let mut fallback = String::new();
    let effective_site_url = resolve_effective_site_url(&ctx, &headers, &mut fallback);

    let page_title = format!("标签 - {}", ctx.site_title);
    let seo_description = format!("浏览所有标签，共 {} 个", tags.len());
    let seo_meta = crate::modules::seo::meta::build_home_meta(
        &page_title,
        &seo_description,
        effective_site_url,
        "",
        "",
    );
    let json_ld = crate::modules::seo::meta::build_home_json_ld(
        &page_title,
        &seo_description,
        effective_site_url,
    );

    let env = build_request_template_env(&state, &ctx, &headers, &csp_nonce.0).await?;
    let template_name = select_template_or_index(&env, "tags.html", "tags_list_template_not_found");

    render_template_html(
        &env,
        template_name,
        minijinja::context! {
            tags => tags,
            posts => Vec::<minijinja::Value>::new(),
            seo_meta => seo_meta,
            json_ld => json_ld,
            current_user => auth,
        },
    )
}

/// 分类列表页：/categories
pub async fn render_categories_list(
    State(state): State<Arc<AppState>>,
    Extension(csp_nonce): Extension<crate::shared::security::CspNonce>,
    headers: HeaderMap,
    auth: Option<crate::shared::auth::AuthUser>,
) -> AppResult<Response> {
    let client_request_id =
        crate::shared::request_id::extract_or_generate_client_request_id(&headers);
    tracing::info!(
        module = "theme",
        event = "render_categories_list",
        client_request_id = %client_request_id,
        authenticated = auth.is_some(),
        "rendering categories list page"
    );

    let categories =
        crate::modules::category::repository::get_all_categories_with_count(&state.pool)
            .await
            .map_err(|e| AppError::Anyhow(anyhow::anyhow!("Database error: {}", e)))?;

    let ctx = TemplateContext::load(&state).await?;
    let mut fallback = String::new();
    let effective_site_url = resolve_effective_site_url(&ctx, &headers, &mut fallback);

    let page_title = format!("分类 - {}", ctx.site_title);
    let seo_description = format!("浏览所有分类，共 {} 个", categories.len());
    let seo_meta = crate::modules::seo::meta::build_home_meta(
        &page_title,
        &seo_description,
        effective_site_url,
        "",
        "",
    );
    let json_ld = crate::modules::seo::meta::build_home_json_ld(
        &page_title,
        &seo_description,
        effective_site_url,
    );

    let env = build_request_template_env(&state, &ctx, &headers, &csp_nonce.0).await?;
    let template_name = select_template_or_index(
        &env,
        "categories.html",
        "categories_list_template_not_found",
    );

    render_template_html(
        &env,
        template_name,
        minijinja::context! {
            categories => categories,
            posts => Vec::<minijinja::Value>::new(),
            seo_meta => seo_meta,
            json_ld => json_ld,
            current_user => auth,
        },
    )
}

/// 标签归档页：/tags/{slug}
pub async fn render_tag_archive(
    State(state): State<Arc<AppState>>,
    Extension(csp_nonce): Extension<crate::shared::security::CspNonce>,
    headers: HeaderMap,
    auth: Option<crate::shared::auth::AuthUser>,
    Path(slug): Path<String>,
    Query(query): Query<ArchivePageQuery>,
) -> AppResult<Response> {
    let client_request_id =
        crate::shared::request_id::extract_or_generate_client_request_id(&headers);
    tracing::info!(
        module = "theme",
        event = "render_tag_archive",
        client_request_id = %client_request_id,
        slug = %slug,
        authenticated = auth.is_some(),
        "rendering tag archive page"
    );

    let tag = match crate::modules::tag::repository::get_by_slug(&state.pool, &slug).await {
        Ok(Some(t)) => t,
        Ok(None) => {
            tracing::warn!(
                module = "theme",
                event = "render_tag_archive_not_found",
                slug = %slug,
                "tag not found"
            );
            return Ok(render_404_page(&state, &headers, &csp_nonce.0).await);
        }
        Err(e) => {
            tracing::error!(
                module = "theme",
                event = "tag_query_error",
                slug = %slug,
                error = %e,
                "database error when querying tag"
            );
            return Ok(render_404_page(&state, &headers, &csp_nonce.0).await);
        }
    };

    let page = query.page;
    let page_size = 20u32;

    let posts = crate::modules::post::repository::list_posts_by_tag_slug(
        &state.pool,
        &slug,
        page,
        page_size,
    )
    .await
    .map_err(|e| AppError::Anyhow(anyhow::anyhow!("Database error: {}", e)))?;

    let total = crate::modules::post::repository::count_posts_by_tag_slug(&state.pool, &slug)
        .await
        .map_err(|e| AppError::Anyhow(anyhow::anyhow!("Database error: {}", e)))?;

    let total_pages = ((total as f64) / (page_size as f64)).ceil() as u32;

    let ctx = match TemplateContext::load(&state).await {
        Ok(c) => c,
        Err(e) => {
            tracing::error!(
                module = "theme",
                event = "tag_archive_template_context_load_failed",
                slug = %slug,
                error = %e,
                "failed to load template context"
            );
            return Ok(render_404_page(&state, &headers, &csp_nonce.0).await);
        }
    };

    let mut fallback = String::new();
    let effective_site_url = resolve_effective_site_url(&ctx, &headers, &mut fallback);

    let page_title = format!("{} - {}", tag.name, ctx.site_title);
    let seo_meta = crate::modules::seo::meta::build_home_meta(
        &page_title,
        &format!("标签 {} 下的所有文章", tag.name),
        effective_site_url,
        "",
        "",
    );
    let json_ld = crate::modules::seo::meta::build_home_json_ld(
        &page_title,
        &format!("标签 {} 下的所有文章", tag.name),
        effective_site_url,
    );

    let env = build_request_template_env(&state, &ctx, &headers, &csp_nonce.0).await?;
    let template_name = select_template_or_index(&env, "tag.html", "tag_template_not_found");

    render_template_html(
        &env,
        template_name,
        minijinja::context! {
            tag => tag,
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

/// 分类归档页：/categories/{slug}
pub async fn render_category_archive(
    State(state): State<Arc<AppState>>,
    Extension(csp_nonce): Extension<crate::shared::security::CspNonce>,
    headers: HeaderMap,
    auth: Option<crate::shared::auth::AuthUser>,
    Path(slug): Path<String>,
    Query(query): Query<ArchivePageQuery>,
) -> AppResult<Response> {
    let client_request_id =
        crate::shared::request_id::extract_or_generate_client_request_id(&headers);
    tracing::info!(
        module = "theme",
        event = "render_category_archive",
        client_request_id = %client_request_id,
        slug = %slug,
        authenticated = auth.is_some(),
        "rendering category archive page"
    );

    let category = match crate::modules::category::repository::get_by_slug(&state.pool, &slug).await
    {
        Ok(Some(c)) => c,
        Ok(None) => {
            tracing::warn!(
                module = "theme",
                event = "render_category_archive_not_found",
                slug = %slug,
                "category not found"
            );
            return Ok(render_404_page(&state, &headers, &csp_nonce.0).await);
        }
        Err(e) => {
            tracing::error!(
                module = "theme",
                event = "category_query_error",
                slug = %slug,
                error = %e,
                "database error when querying category"
            );
            return Ok(render_404_page(&state, &headers, &csp_nonce.0).await);
        }
    };

    let page = query.page;
    let page_size = 20u32;

    let posts = crate::modules::post::repository::list_posts_by_category_slug(
        &state.pool,
        &slug,
        page,
        page_size,
    )
    .await
    .map_err(|e| AppError::Anyhow(anyhow::anyhow!("Database error: {}", e)))?;

    let total = crate::modules::post::repository::count_posts_by_category_slug(&state.pool, &slug)
        .await
        .map_err(|e| AppError::Anyhow(anyhow::anyhow!("Database error: {}", e)))?;

    let total_pages = ((total as f64) / (page_size as f64)).ceil() as u32;

    let ctx = match TemplateContext::load(&state).await {
        Ok(c) => c,
        Err(e) => {
            tracing::error!(
                module = "theme",
                event = "category_archive_template_context_load_failed",
                slug = %slug,
                error = %e,
                "failed to load template context"
            );
            return Ok(render_404_page(&state, &headers, &csp_nonce.0).await);
        }
    };

    let mut fallback = String::new();
    let effective_site_url = resolve_effective_site_url(&ctx, &headers, &mut fallback);

    let page_title = format!("{} - {}", category.name, ctx.site_title);
    let page_description = category
        .description
        .clone()
        .unwrap_or_else(|| format!("分类 {} 下的所有文章", category.name));
    let seo_meta = crate::modules::seo::meta::build_home_meta(
        &page_title,
        &page_description,
        effective_site_url,
        "",
        "",
    );
    let json_ld = crate::modules::seo::meta::build_home_json_ld(
        &page_title,
        &page_description,
        effective_site_url,
    );

    let env = build_request_template_env(&state, &ctx, &headers, &csp_nonce.0).await?;
    let template_name =
        select_template_or_index(&env, "category.html", "category_template_not_found");

    render_template_html(
        &env,
        template_name,
        minijinja::context! {
            category => category,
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
