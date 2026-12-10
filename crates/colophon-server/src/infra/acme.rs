//! 内置 TLS 与 ACME（Let's Encrypt）自动 HTTPS
//!
//! 支持通过 `[tls]` 统一配置（也向后兼容旧 `[acme]`）：
//! - `mode = "off"`：普通 HTTP（由 Nginx / Caddy 等反向代理终止 TLS）
//! - `mode = "acme"`：内置 Let's Encrypt 自动签发与续期（支持 `http-01` 与 `tls-alpn-01`）
//! - `mode = "manual"`：加载本地 PEM 证书与私钥文件（`cert_path` / `key_path`）
//!
//! 注意事项：
//! - 443/80 属于特权端口，非 root 运行需授予 `CAP_NET_BIND_SERVICE`
//!   （systemd unit 中加 `AmbientCapabilities=CAP_NET_BIND_SERVICE`）。
//! - 若站点在 Cloudflare 橙色云代理之后，TLS-ALPN-01 无法穿透，建议改用 `challenge = "http-01"`
//!   或继续使用反向代理方案。
//! - 调试期建议保持 `production = false`（staging），避免触发速率限制。

use std::net::{IpAddr, SocketAddr};
use std::sync::Arc;
use std::time::Duration;

use axum::Router;
use axum::http::{HeaderMap, Uri, header};
use axum::response::{IntoResponse, Redirect, Response};
use futures_util::StreamExt;
use rustls_acme::caches::DirCache;
use rustls_acme::tower::TowerHttp01ChallengeService;
use rustls_acme::{AcmeConfig, UseChallenge};

use crate::bootstrap::config::{AcmeChallenge, AcmeConfig as AcmeSettings, TlsConfig, TlsMode};
use crate::shared::error::{AppError, AppResult};
use crate::state::AppState;

/// 校验 ACME（旧 `[acme]`）配置，提前暴露配置错误。
pub fn validate(settings: &AcmeSettings) -> AppResult<()> {
    validate_acme_fields(&settings.domains, &settings.email)
}

/// 校验统一 `[tls]` 配置，提前暴露配置错误（而不是等到运行时握手失败）。
pub async fn validate_tls(settings: &TlsConfig) -> AppResult<()> {
    match settings.mode {
        TlsMode::Off => Ok(()),
        TlsMode::Acme => validate_acme_fields(&settings.domains, &settings.email),
        TlsMode::Manual => {
            if settings.cert_path.trim().is_empty() {
                return Err(AppError::Internal(
                    "TLS 模式为 manual 但未配置证书路径（tls.cert_path）".into(),
                ));
            }
            if settings.key_path.trim().is_empty() {
                return Err(AppError::Internal(
                    "TLS 模式为 manual 但未配置私钥路径（tls.key_path）".into(),
                ));
            }
            let cert_is_file = tokio::fs::metadata(&settings.cert_path)
                .await
                .is_ok_and(|m| m.is_file());
            if !cert_is_file {
                return Err(AppError::Internal(format!(
                    "TLS 证书文件不存在: {}",
                    settings.cert_path
                )));
            }
            let key_is_file = tokio::fs::metadata(&settings.key_path)
                .await
                .is_ok_and(|m| m.is_file());
            if !key_is_file {
                return Err(AppError::Internal(format!(
                    "TLS 私钥文件不存在: {}",
                    settings.key_path
                )));
            }
            Ok(())
        }
    }
}

fn validate_acme_fields(domains: &[String], email: &str) -> AppResult<()> {
    if domains.is_empty() {
        return Err(AppError::Internal(
            "ACME 已启用但未配置域名（tls.domains / acme.domains）".into(),
        ));
    }
    if email.trim().is_empty() {
        return Err(AppError::Internal(
            "ACME 已启用但未配置联系邮箱（tls.email / acme.email）".into(),
        ));
    }
    if domains.iter().any(|d| d.trim().is_empty()) {
        return Err(AppError::Internal(
            "tls.domains / acme.domains 中存在空域名".into(),
        ));
    }
    Ok(())
}

/// 构建 HTTP 端口（默认 80）路由：
/// - 若提供 HTTP-01 challenge service，先挂载 `/.well-known/acme-challenge/{token}`；
/// - 其余所有请求 308 永久跳转到对应的 `https://` 地址。
fn build_http_router(http01_service: Option<TowerHttp01ChallengeService>) -> Router {
    let router = Router::new().fallback(redirect_to_https);
    match http01_service {
        Some(service) => router.route_service("/.well-known/acme-challenge/{token}", service),
        None => router,
    }
}

/// 根据 `[tls]` / `[acme]` 配置以 HTTPS 启动服务，并在 `http_port` 提供 HTTP-01 质询或 HTTPS 跳转。
pub async fn serve(state: Arc<AppState>, app: Router) -> AppResult<()> {
    let settings = state.config.effective_tls();
    validate_tls(&settings).await?;

    let host: IpAddr =
        state.config.server.host.parse().map_err(|_| {
            AppError::Internal(format!("无效的监听地址: {}", state.config.server.host))
        })?;
    let https_addr = SocketAddr::new(host, settings.https_port);

    let handle = axum_server::Handle::new();
    let shutdown_handle = handle.clone();
    let drain_timeout = Duration::from_secs(state.config.server.graceful_shutdown_timeout_seconds);
    tokio::spawn(async move {
        crate::shutdown::wait_for_shutdown_signal().await;
        shutdown_handle.graceful_shutdown(Some(drain_timeout));
    });

    match settings.mode {
        TlsMode::Off => Err(AppError::Internal("TLS mode is off".into())),
        TlsMode::Acme => {
            let contacts = settings
                .email
                .split(',')
                .map(|addr| format!("mailto:{}", addr.trim()))
                .collect::<Vec<_>>();

            let challenge_type = match settings.challenge {
                AcmeChallenge::Http01 => UseChallenge::Http01,
                AcmeChallenge::TlsAlpn01 => UseChallenge::TlsAlpn01,
            };

            let mut acme = AcmeConfig::new(settings.domains.clone())
                .contact(contacts)
                .cache(DirCache::new(settings.cache_dir.clone()))
                .directory_lets_encrypt(settings.production)
                .challenge_type(challenge_type)
                .state();

            let http01_service = match settings.challenge {
                AcmeChallenge::Http01 => Some(acme.http01_challenge_tower_service()),
                AcmeChallenge::TlsAlpn01 => None,
            };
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

            if settings.http_port != 0 {
                spawn_http_server(host, settings.http_port, http01_service).await?;
            }

            tracing::info!(
                address = %https_addr,
                domains = ?settings.domains,
                challenge = ?settings.challenge,
                production = settings.production,
                "Colophon listening over HTTPS (ACME)"
            );

            axum_server::bind(https_addr)
                .handle(handle)
                .acceptor(acceptor)
                .serve(app.into_make_service_with_connect_info::<SocketAddr>())
                .await
                .map_err(|e| AppError::Internal(format!("HTTPS 服务退出: {e}")))
        }
        TlsMode::Manual => {
            let tls_config = axum_server::tls_rustls::RustlsConfig::from_pem_file(
                &settings.cert_path,
                &settings.key_path,
            )
            .await
            .map_err(|e| AppError::Internal(format!("无法加载手动 TLS 证书或私钥: {e}")))?;

            if settings.http_port != 0 {
                spawn_http_server(host, settings.http_port, None).await?;
            }

            tracing::info!(
                address = %https_addr,
                cert_path = %settings.cert_path,
                "Colophon listening over HTTPS (manual PEM)"
            );

            axum_server::bind_rustls(https_addr, tls_config)
                .handle(handle)
                .serve(app.into_make_service_with_connect_info::<SocketAddr>())
                .await
                .map_err(|e| AppError::Internal(format!("HTTPS 服务退出: {e}")))
        }
    }
}

/// 在 HTTP 端口上响应 ACME HTTP-01 质询（若启用）并将其他请求跳转到 HTTPS
async fn spawn_http_server(
    host: IpAddr,
    port: u16,
    http01_service: Option<TowerHttp01ChallengeService>,
) -> AppResult<()> {
    let addr = SocketAddr::new(host, port);
    let listener = tokio::net::TcpListener::bind(addr).await.map_err(|e| {
        AppError::Internal(format!(
            "无法绑定 HTTP 端口 {addr}（用于 HTTPS 跳转 / ACME HTTP-01）: {e}"
        ))
    })?;

    let http_app = build_http_router(http01_service);
    tokio::spawn(async move {
        if let Err(e) = axum::serve(listener, http_app).await {
            tracing::warn!(error = %e, "HTTP 服务退出");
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
    let path = uri
        .path_and_query()
        .map_or("/", axum::http::uri::PathAndQuery::as_str);
    Redirect::permanent(&format!("https://{host}{path}")).into_response()
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::body::Body;
    use axum::http::{Request, StatusCode};
    use tower::ServiceExt;

    fn settings(domains: Vec<&str>, email: &str) -> AcmeSettings {
        AcmeSettings {
            enabled: true,
            domains: domains.into_iter().map(|d| d.to_string()).collect(),
            email: email.to_string(),
            ..AcmeSettings::default()
        }
    }

    fn tls_acme(challenge: AcmeChallenge, domains: Vec<&str>, email: &str) -> TlsConfig {
        TlsConfig {
            mode: TlsMode::Acme,
            challenge,
            domains: domains.into_iter().map(|d| d.to_string()).collect(),
            email: email.to_string(),
            ..TlsConfig::default()
        }
    }

    #[test]
    fn default_is_disabled() {
        assert!(!AcmeSettings::default().enabled);
        assert_eq!(TlsConfig::default().mode, TlsMode::Off);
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

    #[tokio::test]
    async fn validate_tls_accepts_http01_and_alpn01() {
        assert!(
            validate_tls(&tls_acme(
                AcmeChallenge::Http01,
                vec!["example.com"],
                "a@b.com"
            ))
            .await
            .is_ok()
        );
        assert!(
            validate_tls(&tls_acme(
                AcmeChallenge::TlsAlpn01,
                vec!["example.com"],
                "a@b.com"
            ))
            .await
            .is_ok()
        );
    }

    #[tokio::test]
    async fn validate_tls_manual_checks_paths_and_existing_files() {
        let missing = TlsConfig {
            mode: TlsMode::Manual,
            cert_path: "".into(),
            key_path: "".into(),
            ..TlsConfig::default()
        };
        assert!(validate_tls(&missing).await.is_err());

        let non_existent = TlsConfig {
            mode: TlsMode::Manual,
            cert_path: "/nonexistent/cert.pem".into(),
            key_path: "/nonexistent/key.pem".into(),
            ..TlsConfig::default()
        };
        assert!(validate_tls(&non_existent).await.is_err());

        let dir = tempfile::tempdir().unwrap();
        let cert = dir.path().join("cert.pem");
        let key = dir.path().join("key.pem");
        tokio::fs::write(&cert, b"dummy cert").await.unwrap();
        tokio::fs::write(&key, b"dummy key").await.unwrap();

        let valid = TlsConfig {
            mode: TlsMode::Manual,
            cert_path: cert.to_string_lossy().into_owned(),
            key_path: key.to_string_lossy().into_owned(),
            ..TlsConfig::default()
        };
        assert!(validate_tls(&valid).await.is_ok());
    }

    #[test]
    fn default_ports_match_conventions() {
        let d = AcmeSettings::default();
        assert_eq!(d.https_port, 443);
        assert_eq!(d.http_port, 80);
        assert!(!d.production, "默认应为 staging，避免误触发速率限制");
    }

    #[tokio::test]
    async fn http_router_serves_http01_challenge_and_redirects_other_routes() {
        let acme = AcmeConfig::new(["example.com"])
            .challenge_type(UseChallenge::Http01)
            .state();
        let app = build_http_router(Some(acme.http01_challenge_tower_service()));

        // Unknown token is handled by TowerHttp01ChallengeService (404), not redirected to HTTPS.
        let challenge_res = app
            .clone()
            .oneshot(
                Request::builder()
                    .uri("/.well-known/acme-challenge/nonexistent-token")
                    .header(header::HOST, "example.com")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(challenge_res.status(), StatusCode::NOT_FOUND);

        // Normal HTTP requests redirect permanently to HTTPS preserving host and query.
        let redirect_res = app
            .oneshot(
                Request::builder()
                    .uri("/posts/hello?lang=zh")
                    .header(header::HOST, "example.com")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(redirect_res.status(), StatusCode::PERMANENT_REDIRECT);
        assert_eq!(
            redirect_res.headers().get(header::LOCATION).unwrap(),
            "https://example.com/posts/hello?lang=zh"
        );
    }

    #[tokio::test]
    async fn http_router_without_challenge_redirects_all_paths() {
        let app = build_http_router(None);
        let res = app
            .oneshot(
                Request::builder()
                    .uri("/.well-known/acme-challenge/some-token")
                    .header(header::HOST, "example.com")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(res.status(), StatusCode::PERMANENT_REDIRECT);
        assert_eq!(
            res.headers().get(header::LOCATION).unwrap(),
            "https://example.com/.well-known/acme-challenge/some-token"
        );
    }
}
