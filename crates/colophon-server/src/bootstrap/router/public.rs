use std::sync::Arc;

use axum::{
    Router,
    extract::{Extension, State},
    http::HeaderMap,
    middleware,
    response::{IntoResponse, Redirect, Response},
    routing::{delete, get, patch, post},
};
use axum_governor::GovernorLayer as AxumGovernorLayer;
use tower_http::cors::CorsLayer;

use super::admin::{
    admin_page_auth_guard, redirect_admin_with_trailing_slash, serve_admin_entry, serve_admin_path,
};
use super::{health_check, version_info};
use crate::{modules, state::AppState, ws};

#[derive(serde::Deserialize)]
struct HomeQuery {
    page: Option<String>,
}

async fn render_home_entry(
    axum::extract::Query(query): axum::extract::Query<HomeQuery>,
    State(state): State<Arc<AppState>>,
    Extension(csp_nonce): Extension<crate::shared::security::CspNonce>,
    headers: HeaderMap,
    auth: Option<crate::shared::auth::AuthUser>,
) -> crate::shared::error::AppResult<Response> {
    if !(*state.setup_stage.read().await).is_completed() {
        return Ok(Redirect::temporary("/admin").into_response());
    }
    let page = query
        .page
        .and_then(|s| s.parse::<u32>().ok())
        .unwrap_or(1)
        .max(1);
    modules::theme::handler::render_home(State(state), Extension(csp_nonce), headers, auth, page)
        .await
}

async fn serve_setup_entry() -> impl IntoResponse {
    Redirect::temporary("/admin").into_response()
}

/// 认证相关路由 — register / login / logout / refresh
pub fn auth_routes(
    cors: CorsLayer,
    state: &Arc<AppState>,
    register_limit: AxumGovernorLayer<std::net::IpAddr>,
    login_limit: AxumGovernorLayer<std::net::IpAddr>,
) -> Router<Arc<AppState>> {
    Router::new()
        .route(
            "/api/v1/auth/register",
            post(modules::auth::handler::register).route_layer(register_limit),
        )
        .route(
            "/api/v1/auth/login",
            post(modules::auth::handler::login)
                .route_layer(axum::middleware::from_fn_with_state(
                    Arc::clone(state),
                    crate::shared::security::login_rate_limit,
                ))
                .route_layer(login_limit),
        )
        .route("/api/v1/auth/logout", post(modules::auth::handler::logout))
        .route(
            "/api/v1/auth/refresh",
            post(modules::auth::handler::refresh_token),
        )
        .layer(cors)
}

/// 公共 API — 用户信息、文章、分类、标签
pub fn public_routes() -> Router<Arc<AppState>> {
    Router::new()
        .route("/api/v1/me", get(modules::user::handler::me))
        .route(
            "/api/v1/me/profile",
            patch(modules::user::handler::update_profile),
        )
        .route(
            "/api/v1/me/password",
            patch(modules::user::handler::update_password),
        )
        .route(
            "/api/v1/me/comments",
            get(modules::comment::handler::my_comments),
        )
        .route(
            "/api/v1/me/comments/{id}",
            delete(modules::comment::handler::delete_own_comment),
        )
        .route(
            "/api/v1/posts",
            get(modules::post::handler::list_public_posts),
        )
        .route(
            "/api/v1/preview/{id}",
            get(modules::post::headless::preview)
                .layer(middleware::map_response(modules::post::headless::private)),
        )
        .route("/api/v1/search", get(modules::post::handler::search_posts))
        .route(
            "/api/v1/posts/{slug}",
            get(modules::post::handler::get_public_post),
        )
        .route(
            "/api/v1/categories",
            get(modules::category::handler::list_categories),
        )
        .route("/api/v1/tags", get(modules::tag::handler::list_tags))
}

/// 无需限流的公共端点：health、version、turnstile-config、setup
pub fn unguarded_routes() -> Router<Arc<AppState>> {
    Router::new()
        .route("/api/v1/health", get(health_check))
        .route("/api/v1/version", get(version_info))
        .route("/metrics", get(crate::infra::metrics::metrics_handler))
        .route(
            "/api/v1/turnstile-config",
            get(modules::setup::turnstile_config::get_turnstile_config),
        )
        .route("/api/v1/setup/status", get(modules::setup::handler::status))
        .route(
            "/api/v1/setup/initialize",
            post(modules::setup::handler::initialize),
        )
}

/// 前台页面渲染、静态资源、管理后台 SPA 入口
pub fn theme_routes(state: &Arc<AppState>) -> Router<Arc<AppState>> {
    Router::new()
        .route("/", get(render_home_entry))
        .route("/preview", get(modules::theme::handler::preview_page))
        .route("/posts/{slug}", get(modules::theme::handler::render_post))
        .route(
            "/author/{username}",
            get(modules::theme::handler::render_author_archive),
        )
        .route("/tags", get(modules::theme::handler::render_tags_list))
        .route(
            "/categories",
            get(modules::theme::handler::render_categories_list),
        )
        .route(
            "/tags/{slug}",
            get(modules::theme::handler::render_tag_archive),
        )
        .route("/search", get(modules::theme::handler::render_search))
        .route(
            "/cookie-policy",
            get(modules::theme::handler::render_cookie_policy),
        )
        .route(
            "/categories/{slug}",
            get(modules::theme::handler::render_category_archive),
        )
        .route(
            "/pages/{slug}",
            get(modules::post::handler::render_custom_page),
        )
        .route(
            "/profile",
            get(modules::user::theme_handler::render_profile_page),
        )
        .route(
            "/login",
            get(|| async { axum::response::Redirect::permanent("/admin") }),
        )
        .route(
            "/member/login",
            get(modules::user::theme_handler::render_login_page),
        )
        .route(
            "/register",
            get(modules::user::theme_handler::render_register_page),
        )
        .route(
            "/static/themes/{theme_slug}/{*file_path}",
            get(modules::theme::handler::serve_active_static),
        )
        .route(
            "/uploads/{*file_path}",
            get(modules::theme::handler::serve_upload_static),
        )
        .route(
            "/static/plugins/{plugin_slug}/{*file_path}",
            get(modules::theme::handler::serve_plugin_static),
        )
        .route(
            "/static/{*file_path}",
            get(modules::theme::handler::serve_global_static),
        )
        .route("/setup", get(serve_setup_entry))
        .nest("/admin", {
            Router::new()
                .route("/", get(serve_admin_entry))
                .route("/{*path}", get(serve_admin_path))
                .route_layer(middleware::from_fn_with_state(
                    state.clone(),
                    admin_page_auth_guard,
                ))
        })
        .route("/admin/", get(redirect_admin_with_trailing_slash))
        .route("/sitemap.xml", get(modules::seo::sitemap::serve_sitemap))
        .route("/rss.xml", get(modules::post::feed::render_atom_feed))
        .route("/feed", get(modules::post::feed::redirect_feed_to_rss))
        .route("/robots.txt", get(modules::seo::robots::serve_robots))
        .route(
            "/favicon.ico",
            get(|| async { axum::http::StatusCode::NO_CONTENT }),
        )
        .route("/ws/admin", get(ws::ws_admin_handler))
        .route("/ws/public", get(ws::ws_public_handler))
}
