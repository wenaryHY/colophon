use std::sync::Arc;

use axum::{
    Router,
    extract::{Path, Request, State},
    http::HeaderMap,
    middleware::Next,
    response::{IntoResponse, Redirect, Response},
    routing::{delete, get, patch, post},
};

use super::error_pages::admin_unauthorized_response;
use crate::{admin, modules, state::AppState};

pub async fn serve_admin_index(State(state): State<Arc<AppState>>) -> impl IntoResponse {
    admin::admin_static(Path("index.html".to_string()), State(state)).await
}

pub async fn serve_admin_entry(State(state): State<Arc<AppState>>) -> impl IntoResponse {
    serve_admin_index(State(state)).await.into_response()
}

pub async fn redirect_admin_with_trailing_slash() -> impl IntoResponse {
    Redirect::permanent("/admin")
}

pub async fn serve_admin_path(
    Path(path): Path<String>,
    State(state): State<Arc<AppState>>,
) -> impl IntoResponse {
    if is_admin_asset_path(&path) {
        return admin::admin_static(Path(path), State(state))
            .await
            .into_response();
    }
    serve_admin_index(State(state)).await.into_response()
}

fn is_admin_asset_path(path: &str) -> bool {
    path.contains('.')
}

/// 后端路由层 auth guard — 检查 session cookie 中的 JWT，
/// 解码得到用户角色。Admin 放行，非 admin 返回 401 HTML 页面。
pub async fn admin_page_auth_guard(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    req: Request,
    next: Next,
) -> Response {
    let auth_result = crate::shared::auth::session_token_from_headers(&headers)
        .and_then(|token| crate::infra::jwt::decode_token(&token, &state.config.auth.secret).ok())
        .map(|claims| claims.role);

    match auth_result {
        None => next.run(req).await,
        Some(role) if role.can_access_admin() => next.run(req).await,
        Some(_) => admin_unauthorized_response(),
    }
}

fn admin_category_routes() -> Router<Arc<AppState>> {
    Router::new()
        .route(
            "/api/v1/admin/capabilities",
            get(modules::api_key::handler::capabilities),
        )
        .route(
            "/api/v1/admin/categories",
            post(modules::category::handler::create_category),
        )
        .route(
            "/api/v1/admin/categories/{id}",
            patch(modules::category::handler::update_category)
                .delete(modules::category::handler::delete_category),
        )
        .route(
            "/api/v1/admin/tags",
            post(modules::tag::handler::create_tag),
        )
        .route(
            "/api/v1/admin/tags/{id}",
            patch(modules::tag::handler::update_tag).delete(modules::tag::handler::delete_tag),
        )
}

fn admin_post_routes() -> Router<Arc<AppState>> {
    Router::new()
        .route(
            "/api/v1/posts/{slug}/comments",
            get(modules::comment::handler::list_post_comments)
                .post(modules::comment::handler::create_comment),
        )
        .route(
            "/api/v1/themes/active",
            get(modules::theme::handler::active_theme),
        )
        .route(
            "/api/v1/admin/insights/overview",
            get(modules::post::insights::overview),
        )
        .route(
            "/api/v1/admin/insights/counts",
            get(modules::post::insights::counts),
        )
        .route(
            "/api/v1/admin/insights/runtime",
            get(modules::post::insights::runtime),
        )
        .route(
            "/api/v1/admin/posts",
            get(modules::post::handler::list_admin_posts).post(modules::post::handler::create_post),
        )
        .route(
            "/api/v1/admin/posts/{id}/preview-token",
            post(modules::post::headless::issue).layer(axum::middleware::map_response(
                modules::post::headless::private,
            )),
        )
        .route(
            "/api/v1/admin/posts/document-preview",
            post(modules::post::handler::preview_document),
        )
        .route(
            "/api/v1/admin/posts/{id}",
            get(modules::post::handler::get_admin_post)
                .patch(modules::post::handler::update_post)
                .delete(modules::post::handler::delete_post),
        )
        .route(
            "/api/v1/admin/pages/upload",
            post(modules::post::handler::upload_custom_page),
        )
        .route(
            "/api/v1/admin/posts/{id}/revisions",
            get(modules::post::handler::list_revisions),
        )
        .route(
            "/api/v1/admin/posts/{id}/revisions/{rev_id}",
            get(modules::post::handler::get_revision),
        )
        .route(
            "/api/v1/admin/posts/{id}/revisions/{rev_id}/restore",
            post(modules::post::handler::restore_revision),
        )
}

fn admin_comment_routes() -> Router<Arc<AppState>> {
    Router::new()
        .route(
            "/api/v1/admin/comments",
            get(modules::comment::handler::list_admin_comments),
        )
        .route(
            "/api/v1/admin/comments/{id}/approve",
            post(modules::comment::handler::approve_comment),
        )
        .route(
            "/api/v1/admin/comments/{id}/reject",
            post(modules::comment::handler::reject_comment),
        )
        .route(
            "/api/v1/admin/comments/{id}",
            delete(modules::comment::handler::delete_comment),
        )
        .route(
            "/api/v1/admin/comments/{id}/restore",
            post(modules::comment::handler::restore_comment),
        )
        .route(
            "/api/v1/admin/comments/{id}/purge",
            delete(modules::comment::handler::purge_comment),
        )
}

fn admin_media_routes() -> Router<Arc<AppState>> {
    Router::new()
        .route(
            "/api/v1/admin/media",
            get(modules::media::handler::list_media).post(modules::media::handler::upload_media),
        )
        .route(
            "/api/v1/admin/media/{id}",
            get(modules::media::handler::get_media)
                .delete(modules::media::handler::delete_media)
                .patch(modules::media::handler::rename_media),
        )
        .route(
            "/api/v1/admin/media/{id}/category",
            patch(modules::media::handler::update_media_category),
        )
        .route(
            "/api/v1/admin/media/categories",
            get(modules::media::handler::list_media_categories)
                .post(modules::media::handler::create_media_category),
        )
        .route(
            "/api/v1/admin/media/categories/{id}",
            patch(modules::media::handler::update_media_category_crud)
                .delete(modules::media::handler::delete_media_category),
        )
}

fn admin_theme_routes() -> Router<Arc<AppState>> {
    Router::new()
        .route(
            "/api/v1/admin/layouts/home",
            get(modules::theme::handler::sections::get_home_layout)
                .put(modules::theme::handler::sections::put_home_layout),
        )
        .route(
            "/api/v1/admin/layouts/pages/{id}",
            get(modules::theme::handler::sections::get_page_layout)
                .put(modules::theme::handler::sections::put_page_layout),
        )
        .route(
            "/api/v1/admin/layouts/preview",
            post(modules::theme::handler::sections::preview_layout),
        )
        .route(
            "/api/v1/admin/themes",
            get(modules::theme::handler::list_themes),
        )
        .route(
            "/api/v1/admin/themes/{slug}/detail",
            get(modules::theme::handler::get_theme_detail),
        )
        .route(
            "/api/v1/admin/themes/{slug}/config",
            patch(modules::theme::handler::save_theme_config),
        )
        .route(
            "/api/v1/admin/themes/upload",
            post(modules::theme::handler::upload_theme_archive),
        )
        .route(
            "/api/v1/admin/themes/{slug}/activate",
            post(modules::theme::handler::activate_theme),
        )
        .route(
            "/api/v1/admin/themes/{slug}",
            delete(modules::theme::handler::delete_theme),
        )
        .route(
            "/api/v1/preview/content",
            post(modules::theme::handler::preview_content),
        )
        .route(
            "/api/v1/preview/theme",
            post(modules::theme::handler::preview_theme),
        )
}

fn admin_settings_routes() -> Router<Arc<AppState>> {
    Router::new()
        .route(
            "/api/v1/admin/settings",
            get(modules::setting::handler::list_settings)
                .patch(modules::setting::handler::update_setting),
        )
        .route(
            "/api/v1/admin/settings/batch",
            patch(modules::setting::handler::update_settings_batch),
        )
}

fn admin_backup_routes() -> Router<Arc<AppState>> {
    Router::new()
        .route(
            "/api/v1/admin/backup",
            post(modules::backup::handler::create_backup),
        )
        .route(
            "/api/v1/admin/backup/list",
            get(modules::backup::handler::list_backups),
        )
        .route(
            "/api/v1/admin/backup/restore",
            post(modules::backup::handler::restore_backup),
        )
        .route(
            "/api/v1/admin/backup/schedule",
            get(modules::backup::handler::get_schedule)
                .patch(modules::backup::handler::update_schedule),
        )
        .route(
            "/api/v1/admin/backup/{id}",
            delete(modules::backup::handler::delete_backup)
                .get(modules::backup::handler::download_backup),
        )
        .route(
            "/api/v1/admin/backups/{id}/merge-restore",
            post(modules::backup::handler::merge_restore_backup),
        )
}

fn admin_trash_routes() -> Router<Arc<AppState>> {
    Router::new()
        .route(
            "/api/v1/admin/trash",
            get(modules::trash::handler::list_trash),
        )
        .route(
            "/api/v1/admin/trash/purge-expired",
            post(modules::trash::handler::purge_expired),
        )
        .route(
            "/api/v1/admin/trash/{item_type}/{id}/restore",
            post(modules::trash::handler::restore_item),
        )
        .route(
            "/api/v1/admin/trash/{item_type}/{id}",
            delete(modules::trash::handler::purge_item),
        )
}

fn admin_plugin_routes() -> Router<Arc<AppState>> {
    Router::new()
        .route(
            "/api/v1/admin/plugins/{name}/settings",
            get(modules::plugin::handler::get_settings)
                .put(modules::plugin::handler::update_settings),
        )
        .route(
            "/api/v1/admin/plugins/slots",
            get(modules::plugin::handler::list_slots),
        )
        .route(
            "/api/v1/admin/plugins",
            get(modules::plugin::handler::list_plugins),
        )
        .route(
            "/api/v1/admin/plugins/{name}/toggle",
            post(modules::plugin::handler::toggle_plugin),
        )
}

fn admin_webhook_routes() -> Router<Arc<AppState>> {
    Router::new()
        .route(
            "/api/v1/admin/webhooks",
            get(modules::webhook::handler::list_webhooks)
                .post(modules::webhook::handler::create_webhook),
        )
        .route(
            "/api/v1/admin/webhooks/{id}",
            get(modules::webhook::handler::get_webhook)
                .patch(modules::webhook::handler::update_webhook)
                .delete(modules::webhook::handler::delete_webhook),
        )
        .route(
            "/api/v1/admin/webhooks/{id}/deliveries",
            get(modules::webhook::handler::list_deliveries),
        )
}

fn admin_apikey_routes() -> Router<Arc<AppState>> {
    Router::new()
        .route(
            "/api/v1/admin/api-keys",
            get(modules::api_key::handler::list_api_keys)
                .post(modules::api_key::handler::create_api_key),
        )
        .route(
            "/api/v1/admin/api-keys/{id}",
            patch(modules::api_key::handler::update_api_key)
                .delete(modules::api_key::handler::revoke_api_key),
        )
}

fn admin_sysinfo_routes() -> Router<Arc<AppState>> {
    Router::new().route(
        "/api/v1/admin/sysinfo",
        get(modules::setting::sysinfo::sysinfo),
    )
}

/// 合并所有管理后台路由（不含插件动态路由，插件路由在 `build_router` 中合并）
pub fn admin_routes() -> Router<Arc<AppState>> {
    Router::new()
        .merge(admin_category_routes())
        .merge(admin_post_routes())
        .merge(admin_comment_routes())
        .merge(admin_media_routes())
        .merge(admin_theme_routes())
        .merge(admin_settings_routes())
        .merge(admin_backup_routes())
        .merge(admin_trash_routes())
        .merge(admin_plugin_routes())
        .merge(admin_webhook_routes())
        .merge(admin_apikey_routes())
        .merge(admin_sysinfo_routes())
}
