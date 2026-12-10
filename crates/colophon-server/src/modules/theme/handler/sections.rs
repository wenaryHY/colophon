use std::sync::Arc;

use axum::{
    Json,
    extract::{Path, State},
};
use serde::Serialize;
use utoipa::ToSchema;

use crate::{
    modules::theme::{
        context::TemplateContext,
        engine, repository,
        sections::{
            SectionSchema,
            layout::{
                SectionLayout, load_home_layout, load_page_layout, save_home_layout,
                save_page_layout,
            },
            load_section_schema, render_sections, validate_sections,
        },
    },
    shared::{
        auth::AdminUser,
        error::{AppError, AppResult},
        response::ApiResponse,
    },
    state::AppState,
};

#[derive(Serialize, ToSchema)]
pub struct LayoutEditorData {
    pub layout: SectionLayout,
    pub schema: SectionSchema,
}

#[derive(Serialize, ToSchema)]
pub struct SectionPreview {
    pub html: String,
}

#[utoipa::path(
    get, path = "/api/v1/admin/layouts/home", tag = "admin.themes",
    responses((status = 200, body = ApiResponse<LayoutEditorData>)),
    security(("jwt" = []))
)]
pub async fn get_home_layout(
    State(state): State<Arc<AppState>>,
    _admin: AdminUser,
) -> AppResult<Json<ApiResponse<LayoutEditorData>>> {
    let active_theme = repository::get_active_theme(&state.pool).await?;
    let schema = load_section_schema(&state.theme_dir, &active_theme).await?;
    let layout = load_home_layout(&state.pool).await?;
    Ok(Json(ApiResponse::success(LayoutEditorData {
        layout,
        schema,
    })))
}

#[utoipa::path(
    put, path = "/api/v1/admin/layouts/home", tag = "admin.themes",
    request_body = SectionLayout,
    responses((status = 200, body = ApiResponse<SectionLayout>)),
    security(("jwt" = []))
)]
pub async fn put_home_layout(
    State(state): State<Arc<AppState>>,
    _admin: AdminUser,
    Json(layout): Json<SectionLayout>,
) -> AppResult<Json<ApiResponse<SectionLayout>>> {
    let active_theme = repository::get_active_theme(&state.pool).await?;
    let schema = load_section_schema(&state.theme_dir, &active_theme).await?;
    validate_sections(&layout.blocks, &schema)?;
    save_home_layout(&state.pool, &layout).await?;
    Ok(Json(ApiResponse::success(layout)))
}

#[utoipa::path(
    get, path = "/api/v1/admin/layouts/pages/{id}", tag = "admin.themes",
    params(("id" = String, Path)),
    responses((status = 200, body = ApiResponse<LayoutEditorData>)),
    security(("jwt" = []))
)]
pub async fn get_page_layout(
    State(state): State<Arc<AppState>>,
    _admin: AdminUser,
    Path(id): Path<String>,
) -> AppResult<Json<ApiResponse<LayoutEditorData>>> {
    let active_theme = repository::get_active_theme(&state.pool).await?;
    let schema = load_section_schema(&state.theme_dir, &active_theme).await?;
    let layout = load_page_layout(&state.pool, &id).await?;
    Ok(Json(ApiResponse::success(LayoutEditorData {
        layout,
        schema,
    })))
}

#[utoipa::path(
    put, path = "/api/v1/admin/layouts/pages/{id}", tag = "admin.themes",
    params(("id" = String, Path)),
    request_body = SectionLayout,
    responses((status = 200, body = ApiResponse<SectionLayout>)),
    security(("jwt" = []))
)]
pub async fn put_page_layout(
    State(state): State<Arc<AppState>>,
    _admin: AdminUser,
    Path(id): Path<String>,
    Json(layout): Json<SectionLayout>,
) -> AppResult<Json<ApiResponse<SectionLayout>>> {
    let active_theme = repository::get_active_theme(&state.pool).await?;
    let schema = load_section_schema(&state.theme_dir, &active_theme).await?;
    validate_sections(&layout.blocks, &schema)?;
    save_page_layout(&state.pool, &id, &layout).await?;
    Ok(Json(ApiResponse::success(layout)))
}

pub(crate) async fn render_layout(
    env: minijinja::Environment<'static>,
    layout: SectionLayout,
    schema: SectionSchema,
) -> AppResult<String> {
    tokio::task::spawn_blocking(move || render_sections(&env, &layout.blocks, &schema))
        .await
        .map_err(|error| AppError::Anyhow(error.into()))?
}

#[utoipa::path(
    post, path = "/api/v1/admin/layouts/preview", tag = "admin.themes",
    request_body = SectionLayout,
    responses((status = 200, body = ApiResponse<SectionPreview>)),
    security(("jwt" = []))
)]
pub async fn preview_layout(
    State(state): State<Arc<AppState>>,
    _admin: AdminUser,
    Json(layout): Json<SectionLayout>,
) -> AppResult<Json<ApiResponse<SectionPreview>>> {
    let ctx = TemplateContext::load(&state).await?;
    let schema = load_section_schema(&state.theme_dir, &ctx.active_theme).await?;
    validate_sections(&layout.blocks, &schema)?;
    let env = {
        let plugins = state.plugin_manager.read().await;
        engine::build_template_engine(
            &ctx,
            &state.theme_dir,
            &plugins,
            &state.template_env_cache,
            &state.asset_manifest,
            None,
        )
        .await?
    };
    let html = render_layout(env, layout, schema).await?;
    Ok(Json(ApiResponse::success(SectionPreview { html })))
}
