use std::sync::Arc;

use axum::http::{HeaderName, HeaderValue, Method, request::Parts as RequestParts};
use axum_governor::GovernorConfigBuilder as AxumGovernorConfigBuilder;
use axum_governor::GovernorLayer as AxumGovernorLayer;
use axum_governor::{Quota, nz};
use tower_http::cors::{AllowOrigin, CorsLayer};

use crate::{shared::security::ForwardedIpExtractor, state::AppState};

fn matches_cached_origin(cache: &Arc<tokio::sync::RwLock<String>>, origin: &HeaderValue) -> bool {
    if let Ok(cached) = cache.try_read() {
        if cached.is_empty() {
            return false;
        }
        if let Ok(parsed) = url::Url::parse(&cached) {
            let origin_str = parsed.origin().unicode_serialization();
            if let Ok(expected) = origin_str.parse::<HeaderValue>() {
                return expected == origin;
            }
        }
    }
    false
}

/// 构建 CORS 层 — 允许 localhost / 127.0.0.1 / 配置中的 `site_url` / `admin_url`
pub fn configure_cors(state: &AppState) -> CorsLayer {
    let port = state.config.server.port;
    let is_production = state.config.is_production();

    let mut base_origins: Vec<HeaderValue> = [
        format!("http://localhost:{port}"),
        format!("http://127.0.0.1:{port}"),
    ]
    .into_iter()
    .filter_map(|origin| origin.parse::<HeaderValue>().ok())
    .collect();

    if !is_production && port != 5173 {
        base_origins.push(HeaderValue::from_static("http://localhost:5173"));
        base_origins.push(HeaderValue::from_static("http://127.0.0.1:5173"));
    }

    let site_url_cache = state.site_url.clone();
    let admin_url_cache = state.admin_url.clone();
    let allow_origin =
        AllowOrigin::predicate(move |origin: &HeaderValue, _parts: &RequestParts| {
            if base_origins.iter().any(|item| item == origin) {
                return true;
            }
            matches_cached_origin(&site_url_cache, origin)
                || matches_cached_origin(&admin_url_cache, origin)
        });

    CorsLayer::new()
        .allow_origin(allow_origin)
        .allow_credentials(true)
        .allow_methods([
            Method::GET,
            Method::POST,
            Method::PATCH,
            Method::DELETE,
            Method::OPTIONS,
        ])
        .allow_headers([
            axum::http::header::AUTHORIZATION,
            axum::http::header::CONTENT_TYPE,
            axum::http::header::ACCEPT,
            axum::http::header::ORIGIN,
            HeaderName::from_static("x-client-request-id"),
            HeaderName::from_static("x-api-key"),
        ])
        .expose_headers([
            HeaderName::from_static("x-client-request-id"),
            HeaderName::from_static("x-request-id"),
        ])
}

/// 三种限流级别的 Governor layer。
pub struct RateLimitLayers {
    /// 注册接口：每秒 1 次，突发 3 次
    pub register: AxumGovernorLayer<std::net::IpAddr>,
    /// 登录接口：极严苛（Argon2 极度耗费 CPU）— 每 10 秒 1 次，突发 3 次
    pub login: AxumGovernorLayer<std::net::IpAddr>,
    /// 普通 API 接口：防爬虫 — 每秒 10 次，突发 50 次
    pub api: AxumGovernorLayer<std::net::IpAddr>,
}

fn build_rate_limit_layer(
    trusted_proxies: Vec<std::net::IpAddr>,
    quota: Quota,
) -> AxumGovernorLayer<std::net::IpAddr> {
    AxumGovernorLayer::new(
        AxumGovernorConfigBuilder::default()
            .with_extractor(ForwardedIpExtractor { trusted_proxies })
            .quota_default(quota)
            .finish()
            .expect("governor config with compile-time non-zero quota must succeed"),
    )
}

#[must_use]
pub fn configure_rate_limits(trusted_proxies: Vec<std::net::IpAddr>) -> RateLimitLayers {
    RateLimitLayers {
        register: build_rate_limit_layer(
            trusted_proxies.clone(),
            Quota::requests_per_second(nz!(1u32)).burst(nz!(3u32)),
        ),
        login: build_rate_limit_layer(
            trusted_proxies.clone(),
            Quota::seconds_per_request(nz!(10u32)).burst(nz!(3u32)),
        ),
        api: build_rate_limit_layer(
            trusted_proxies,
            Quota::requests_per_second(nz!(10u32)).burst(nz!(50u32)),
        ),
    }
}
