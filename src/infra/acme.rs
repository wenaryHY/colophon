//! 内置 ACME（Let's Encrypt）自动 HTTPS
//!
//! 仅在 `[acme] enabled = true` 时启用。启用后 Colophon 自行完成
//! **TLS-ALPN-01**（443 端口）挑战、证书申请与续期，因此无需再部署 Nginx。
//!
//! 注意事项：
//! - 443/80 属于特权端口，非 root 运行需授予 `CAP_NET_BIND_SERVICE`
//!   （systemd unit 中加 `AmbientCapabilities=CAP_NET_BIND_SERVICE`）。
//! - 若站点在 Cloudflare 橙色云代理之后，TLS-ALPN-01 无法穿透，
//!   应改为 DNS-01 或继续使用反向代理方案。
//! - 调试期建议保持 `production = false`（staging），避免触发速率限制。

use std::net::{IpAddr, SocketAddr};
use std::sync::Arc;

use axum::http::{header, HeaderMap, Uri};
use axum::response::{IntoResponse, Redirect, Response};
use axum::Router;
use futures_util::StreamExt;
use rustls_acme::caches::DirCache;
use rustls_acme::AcmeConfig;

use crate::bootstrap::config::AcmeConfig as AcmeSettings;
use crate::shared::error::{AppError, AppResult};
use crate::state::AppState;

/// 校验 ACME 配置，提前暴露配置错误（而不是等到运行时握手失败）
pub fn validate(settings: &AcmeSettings) -> AppResult<()> {
    if settings.domains.is_empty() {
        return Err(AppError::Internal(
            "ACME 已启用但未配置域名（acme.domains）".into(),
        ));
    }
    if settings.email.trim().is_empty() {
        return Err(AppError::Internal(
            "ACME 已启用但未配置联系邮箱（acme.email）".into(),
        ));
    }
    if settings.domains.iter().any(|d| d.trim().is_empty()) {
        return Err(AppError::Internal("acme.domains 中存在空域名".into()));
    }
    Ok(())
}

/// 以 HTTPS 方式启动服务，并在 `http_port` 上提供到 HTTPS 的跳转。
pub async fn serve(state: Arc<AppState>, app: Router) -> AppResult<()> {
    let settings = state.config.acme.clone();
    validate(&settings)?;

    let host: IpAddr =
        state.config.server.host.parse().map_err(|_| {
            AppError::Internal(format!("无效的监听地址: {}", state.config.server.host))
        })?;

    let contacts = settings
        .email
        .split(',')
        .map(|addr| format!("mailto:{}", addr.trim()))
        .collect::<Vec<_>>();

    // AcmeState 的具体类型由类型推断确定，不显式标注
    let mut acme = AcmeConfig::new(settings.domains.clone())
        .contact(contacts)
        .cache(DirCache::new(settings.cache_dir.clone()))
        .directory_lets_encrypt(settings.production)
        .state();

    let acceptor = acme.axum_acceptor(acme.default_rustls_config());

    // 后台驱动 ACME 状态机：申请 / 续期 / 错误处理
    tokio::spawn(async move {
        while let Some(event) = acme.next().await {
            match event {
                Ok(ok) => tracing::info!(?ok, "ACME 事件"),
                Err(err) => tracing::warn!(?err, "ACME 错误"),
            }
        }
    });

    spawn_http_redirect(host, settings.http_port).await?;

    let https_addr = SocketAddr::new(host, settings.https_port);
    tracing::info!(
        address = %https_addr,
        domains = ?settings.domains,
        production = settings.production,
        "Colophon listening over HTTPS (ACME)"
    );

    axum_server::bind(https_addr)
        .acceptor(acceptor)
        .serve(app.into_make_service_with_connect_info::<SocketAddr>())
        .await
        .map_err(|e| AppError::Internal(format!("HTTPS 服务退出: {e}")))
}

/// 在 HTTP 端口上把所有请求 301 跳转到 HTTPS
async fn spawn_http_redirect(host: IpAddr, port: u16) -> AppResult<()> {
    let addr = SocketAddr::new(host, port);
    let listener = tokio::net::TcpListener::bind(addr).await.map_err(|e| {
        AppError::Internal(format!("无法绑定 HTTP 端口 {addr}（用于 HTTPS 跳转）: {e}"))
    })?;

    let redirect_app = Router::new().fallback(redirect_to_https);
    tokio::spawn(async move {
        if let Err(e) = axum::serve(listener, redirect_app).await {
            tracing::warn!(error = %e, "HTTP 跳转服务退出");
        }
    });
    Ok(())
}

/// 保留原始 Host 与路径，仅把 scheme 换成 https
async fn redirect_to_https(headers: HeaderMap, uri: Uri) -> Response {
    let host = headers
        .get(header::HOST)
        .and_then(|value| value.to_str().ok())
        .unwrap_or("localhost");
    let path = uri.path_and_query().map(|pq| pq.as_str()).unwrap_or("/");
    Redirect::permanent(&format!("https://{host}{path}")).into_response()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn settings(domains: Vec<&str>, email: &str) -> AcmeSettings {
        AcmeSettings {
            enabled: true,
            domains: domains.into_iter().map(|d| d.to_string()).collect(),
            email: email.to_string(),
            ..AcmeSettings::default()
        }
    }

    #[test]
    fn default_is_disabled() {
        assert!(!AcmeSettings::default().enabled);
    }

    #[test]
    fn validate_rejects_empty_domains() {
        assert!(validate(&settings(vec![], "a@b.com")).is_err());
    }

    #[test]
    fn validate_rejects_empty_email() {
        assert!(validate(&settings(vec!["example.com"], "")).is_err());
    }

    #[test]
    fn validate_rejects_blank_domain_entry() {
        assert!(validate(&settings(vec!["example.com", "  "], "a@b.com")).is_err());
    }

    #[test]
    fn validate_accepts_complete_config() {
        assert!(validate(&settings(vec!["example.com"], "a@b.com")).is_ok());
    }

    #[test]
    fn default_ports_match_conventions() {
        let d = AcmeSettings::default();
        assert_eq!(d.https_port, 443);
        assert_eq!(d.http_port, 80);
        assert!(!d.production, "默认应为 staging，避免误触发速率限制");
    }
}
