pub mod admin;
pub mod cors;
pub mod error_pages;
pub mod public;

use std::sync::Arc;

use axum::{Router, extract::State, response::IntoResponse, routing::get};
use tower::ServiceBuilder;
use tower_http::{compression::CompressionLayer, trace::TraceLayer};
use utoipa::OpenApi;

use self::admin::admin_routes;
use self::cors::{RateLimitLayers, configure_cors, configure_rate_limits};
use self::public::{auth_routes, public_routes, theme_routes, unguarded_routes};
use crate::{modules, state::AppState};

pub use self::admin::serve_admin_index;

/// 健康检查响应体。
///
/// 始终返回 200，DB 故障通过 body 中的 `status`/`db` 字段表达，
/// 避免触发监控系统的 5xx 告警。
#[derive(Debug, serde::Serialize, utoipa::ToSchema)]
pub struct HealthResponse {
    /// 服务整体状态：`"ok"` | `"degraded"`
    pub status: String,
    /// 数据库连通性：`"ok"` | `"error"`
    pub db: String,
}

#[utoipa::path(
    get,
    path = "/api/v1/health",
    tag = "system",
    responses(
        (status = 200, description = "服务健康状态", body = crate::shared::response::ApiResponse<HealthResponse>),
    )
)]
pub async fn health_check(State(state): State<Arc<AppState>>) -> impl IntoResponse {
    let db_ok = sqlx::query_scalar::<_, String>("SELECT 'ok'")
        .fetch_one(&state.pool)
        .await
        .is_ok();

    let status = if db_ok { "ok" } else { "degraded" };
    axum::Json(HealthResponse {
        status: status.to_string(),
        db: if db_ok { "ok" } else { "error" }.to_string(),
    })
}

pub async fn version_info() -> impl IntoResponse {
    axum::Json(serde_json::json!({
        "name": env!("CARGO_PKG_NAME"),
        "version": env!("CARGO_PKG_VERSION")
    }))
}

pub async fn build_router(state: Arc<AppState>) -> Router {
    let cors = configure_cors(&state);

    let trusted_proxies: Vec<std::net::IpAddr> = state
        .config
        .server
        .trusted_proxies
        .iter()
        .filter_map(|s| s.parse().ok())
        .collect();

    let RateLimitLayers {
        register,
        login,
        api,
    } = configure_rate_limits(trusted_proxies);

    let auth = auth_routes(cors.clone(), &state, register, login);
    let unguarded = unguarded_routes();
    let theme = theme_routes(&state);

    let trace_layer = {
        use crate::shared::request_id::current_request_id;

        TraceLayer::new_for_http()
            .make_span_with(|request: &axum::http::Request<axum::body::Body>| {
                let request_id = current_request_id().unwrap_or_else(|| "unknown".into());
                tracing::info_span!(
                    "http_request",
                    client_request_id = %request_id,
                    method = %request.method(),
                    uri = %request.uri(),
                    latency_ms = tracing::field::Empty,
                )
            })
            .on_response(
                |response: &axum::http::Response<_>,
                 latency: std::time::Duration,
                 span: &tracing::Span| {
                    let status = response.status().as_u16();
                    let latency_ms = u64::try_from(latency.as_millis()).unwrap_or(u64::MAX);
                    span.record("latency_ms", latency_ms);
                    tracing::info!(
                        target: "colophon::http",
                        status = status,
                        latency_ms = latency.as_millis(),
                        "response completed"
                    );
                },
            )
    };

    let v1 = public_routes()
        .merge(admin_routes())
        .merge(state.plugin_manager.read().await.collect_routes(&state))
        .layer(api)
        .layer(axum::middleware::from_fn(
            crate::shared::security::log_rate_limited,
        ))
        .layer(cors.clone());

    let router = theme
        .merge(unguarded)
        .merge(auth)
        .merge(v1)
        .layer(
            ServiceBuilder::new()
                .layer(trace_layer)
                .layer(CompressionLayer::new()),
        )
        .layer(axum::middleware::from_fn(
            crate::shared::security::security_headers,
        ))
        .layer(axum::middleware::from_fn(
            crate::shared::request_id::request_id_context,
        ))
        .layer(axum::middleware::from_fn_with_state(
            state.clone(),
            crate::infra::i18n_middleware::inject_language,
        ))
        .layer(axum::middleware::from_fn(
            crate::infra::metrics::track_metrics,
        ))
        .fallback(get(modules::theme::handler::fallback_404))
        .with_state(state.clone());

    if state.config.is_production() {
        router
    } else {
        router.merge(utoipa_swagger_ui::SwaggerUi::new("/api/docs").url(
            "/api-docs/openapi.json",
            crate::bootstrap::openapi::ApiDoc::openapi(),
        ))
    }
}
