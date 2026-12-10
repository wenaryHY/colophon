use anyhow::{Result, bail};
use serde::Deserialize;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Deserialize)]
pub struct AppConfig {
    pub server: ServerConfig,
    pub database: DatabaseConfig,
    pub auth: AuthConfig,
    pub storage: StorageConfig,
    pub media: MediaConfig,
    pub theme: ThemeConfig,
    pub site: SiteConfig,
    pub paths: PathsConfig,
    pub runtime: RuntimeConfig,
    pub webhook: WebhookConfig,
    #[serde(default)]
    pub mcp: McpConfig,
    #[serde(default)]
    pub mail: MailConfig,
    #[serde(default)]
    pub acme: AcmeConfig,
    #[serde(default)]
    pub tls: TlsConfig,
}

#[derive(Debug, Clone, Deserialize)]
pub struct ServerConfig {
    pub host: String,
    pub port: u16,
    /// 优雅关闭最长等待时间（秒）。SIGTERM 到达后停止接受新连接，
    /// 等待现有请求在该时间内完成，超时后强制退出。
    #[serde(default = "default_graceful_shutdown_timeout_seconds")]
    pub graceful_shutdown_timeout_seconds: u64,
    /// M-1: 可信代理 IP 列表，仅这些来源的 X-Forwarded-For 会被信任
    #[serde(default = "default_trusted_proxies")]
    pub trusted_proxies: Vec<String>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct DatabaseConfig {
    pub url: String,
}

#[derive(Debug, Clone, Deserialize)]
pub struct AuthConfig {
    pub secret: String,
    /// 访问令牌默认存活时长（秒），必须为正整数
    pub expires_in_seconds: u64,
    /// Cloudflare Turnstile secret key（可选，为空则跳过验证）
    #[serde(default)]
    pub turnstile_secret: String,
    /// Cloudflare Turnstile 前端 site key（可选，为空则不渲染 widget）
    #[serde(default)]
    pub turnstile_site_key: String,
    /// 是否给 cookie 加 Secure 标记（默认 false；ACME 成功后自动改 true，或手动设环境变量）
    #[serde(default)]
    pub cookie_secure: bool,
    /// M-7: Refresh token 过期时间（秒），默认 604800（7 天）
    /// `环境变量：COLOPHON__AUTH__REFRESH_TOKEN_TTL_SECONDS`
    pub refresh_token_ttl_seconds: Option<u64>,
}

/// 媒体存储后端驱动类型
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum StorageDriver {
    /// `SQLite` BLOB 存储（默认：媒体存入 `media_blobs` 表，实现真单文件备份）
    #[default]
    Sqlite,
    /// 本地文件系统存储（写入 `storage.upload_dir` 目录）
    Local,
    /// 兼容 S3 的对象存储（需要开启 Cargo feature `s3` 编译）
    S3,
}

/// S3 / R2 / `MinIO` 媒体存储配置（`[storage.s3]`）
#[derive(Debug, Clone, Default, Deserialize)]
pub struct S3StorageConfig {
    #[serde(default)]
    pub bucket: String,
    #[serde(default = "default_s3_region")]
    pub region: String,
    #[serde(default)]
    pub endpoint: String,
    #[serde(default)]
    pub prefix: String,
    #[serde(default)]
    pub access_key_id: String,
    #[serde(default)]
    pub secret_access_key: String,
    #[serde(default)]
    pub public_url: String,
    #[serde(default)]
    pub force_path_style: bool,
}

fn default_s3_region() -> String {
    "us-east-1".to_string()
}

#[derive(Debug, Clone, Deserialize)]
pub struct StorageConfig {
    #[serde(default)]
    pub driver: StorageDriver,
    pub upload_dir: String,
    pub max_upload_size_mb: u64,
    pub static_dir: String,
    #[serde(default)]
    pub s3: S3StorageConfig,
}

#[derive(Debug, Clone, Deserialize)]
pub struct MediaConfig {
    #[serde(default = "default_webp_enabled")]
    pub webp_enabled: bool,
    #[serde(default = "default_webp_quality")]
    pub webp_quality: u8,
    #[serde(default = "default_webp_max_edge")]
    pub webp_max_edge: u32,
    #[serde(default = "default_webp_max_concurrent")]
    pub webp_max_concurrent: usize,
}

fn default_webp_enabled() -> bool {
    true
}
fn default_webp_quality() -> u8 {
    75
}
fn default_webp_max_edge() -> u32 {
    2048
}
fn default_webp_max_concurrent() -> usize {
    1
}

#[allow(dead_code)]
#[derive(Debug, Clone, Deserialize)]
pub struct ThemeConfig {
    pub theme_dir: String,
    pub active_theme_fallback: String,
    pub default_mode: String,
}

#[derive(Debug, Clone, Deserialize)]
pub struct SiteConfig {
    /// 站点时区（IANA 时区标识符），用于备份 Cron 表达式计算
    #[serde(default = "default_site_timezone")]
    pub site_timezone: String,
}

fn default_site_timezone() -> String {
    "UTC".to_string()
}

#[derive(Debug, Clone, Deserialize)]
pub struct PathsConfig {
    pub admin_dist_dir: String,
}

#[derive(Debug, Clone, Deserialize)]
pub struct RuntimeConfig {
    pub mode: String,
}

#[derive(Debug, Clone, Deserialize)]
pub struct WebhookConfig {
    #[serde(default = "default_webhook_max_concurrency")]
    pub max_concurrency: usize,
    #[serde(default = "default_webhook_timeout_seconds")]
    pub timeout_seconds: u64,
}

fn default_webhook_max_concurrency() -> usize {
    5
}
fn default_webhook_timeout_seconds() -> u64 {
    60
}

/// 邮件通知配置。
///
/// 默认关闭（`enabled = false`）——未配置 SMTP 时所有发送调用都是空操作，
/// 因此自托管用户无需任何邮件设置也能正常启动。
#[derive(Debug, Clone, Deserialize)]
pub struct MailConfig {
    #[serde(default)]
    pub enabled: bool,
    #[serde(default)]
    pub host: String,
    #[serde(default = "default_mail_port")]
    pub port: u16,
    #[serde(default)]
    pub username: String,
    #[serde(default)]
    pub password: String,
    /// 发件地址；为空时发送会被跳过
    #[serde(default)]
    pub from_address: String,
    #[serde(default = "default_mail_from_name")]
    pub from_name: String,
    /// 传输加密方式：`none` | `tls` | `starttls`
    #[serde(default = "default_mail_encryption")]
    pub encryption: String,
    #[serde(default = "default_mail_timeout_seconds")]
    pub timeout_seconds: u64,
}

fn default_mail_port() -> u16 {
    587
}
fn default_mail_from_name() -> String {
    "Colophon".to_string()
}
fn default_mail_encryption() -> String {
    "starttls".to_string()
}
fn default_mail_timeout_seconds() -> u64 {
    10
}

/// 内置 ACME 自动 HTTPS 配置。
///
/// 默认关闭：关闭时服务走普通 HTTP（由反向代理终止 TLS），
/// 这也是自托管场景下最常见、最稳妥的部署方式。
/// 开启后 Colophon 自行申请并续期 Let's Encrypt 证书，可省去 Nginx。
#[derive(Debug, Clone, Deserialize)]
pub struct AcmeConfig {
    #[serde(default)]
    pub enabled: bool,
    /// 证书域名列表，第一个作为主域名
    #[serde(default)]
    pub domains: Vec<String>,
    /// ACME 账户联系邮箱（用于证书到期通知）
    #[serde(default)]
    pub email: String,
    /// 证书缓存目录
    #[serde(default = "default_acme_cache_dir")]
    pub cache_dir: String,
    /// `true` 使用 Let's Encrypt 生产环境；`false` 使用 staging（有速率限制豁免，但证书不被浏览器信任）
    #[serde(default)]
    pub production: bool,
    /// HTTPS 监听端口
    #[serde(default = "default_acme_https_port")]
    pub https_port: u16,
    /// HTTP 监听端口（HTTP-01 挑战与跳转）
    #[serde(default = "default_acme_http_port")]
    pub http_port: u16,
}

fn default_acme_cache_dir() -> String {
    "acme-cache".to_string()
}
fn default_acme_https_port() -> u16 {
    443
}
fn default_acme_http_port() -> u16 {
    80
}

impl Default for AcmeConfig {
    fn default() -> Self {
        Self {
            enabled: false,
            domains: Vec::new(),
            email: String::new(),
            cache_dir: default_acme_cache_dir(),
            production: false,
            https_port: default_acme_https_port(),
            http_port: default_acme_http_port(),
        }
    }
}

/// TLS 工作模式
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum TlsMode {
    /// 不启用 TLS（普通 HTTP，由外部反向代理终止 TLS）
    #[default]
    Off,
    /// 使用内置 ACME（Let's Encrypt）自动申请与续期证书
    Acme,
    /// 使用手动提供的 PEM 证书与私钥文件
    Manual,
}

/// ACME 质询校验方式
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Deserialize)]
pub enum AcmeChallenge {
    /// HTTP-01 质询（通过 `http_port` 的 `/.well-known/acme-challenge/` 响应）
    #[default]
    #[serde(rename = "http-01", alias = "http01")]
    Http01,
    /// TLS-ALPN-01 质询（直接通过 `https_port` 握手完成）
    #[serde(rename = "tls-alpn-01", alias = "tls_alpn_01", alias = "tlsalpn01")]
    TlsAlpn01,
}

/// 统一 TLS 配置（`[tls]`）。
///
/// 推荐替代旧 `[acme]` 配置段；当 `mode = "off"` 且 `[acme].enabled = true` 时，
/// `AppConfig::effective_tls()` 会自动回退转换 `[acme]` 为 `TlsMode::Acme` + `TlsAlpn01`。
#[derive(Debug, Clone, Deserialize)]
pub struct TlsConfig {
    #[serde(default)]
    pub mode: TlsMode,
    #[serde(default)]
    pub challenge: AcmeChallenge,
    #[serde(default)]
    pub domains: Vec<String>,
    #[serde(default)]
    pub email: String,
    #[serde(default = "default_acme_cache_dir")]
    pub cache_dir: String,
    #[serde(default)]
    pub production: bool,
    #[serde(default)]
    pub cert_path: String,
    #[serde(default)]
    pub key_path: String,
    #[serde(default = "default_acme_https_port")]
    pub https_port: u16,
    #[serde(default = "default_acme_http_port")]
    pub http_port: u16,
}

impl Default for TlsConfig {
    fn default() -> Self {
        Self {
            mode: TlsMode::Off,
            challenge: AcmeChallenge::Http01,
            domains: Vec::new(),
            email: String::new(),
            cache_dir: default_acme_cache_dir(),
            production: false,
            cert_path: String::new(),
            key_path: String::new(),
            https_port: default_acme_https_port(),
            http_port: default_acme_http_port(),
        }
    }
}

/// 与 serde 默认值保持一致：配置中缺少 `[mail]` 段时不会退化成 `port = 0`。
impl Default for MailConfig {
    fn default() -> Self {
        Self {
            enabled: false,
            host: String::new(),
            port: default_mail_port(),
            username: String::new(),
            password: String::new(),
            from_address: String::new(),
            from_name: default_mail_from_name(),
            encryption: default_mail_encryption(),
            timeout_seconds: default_mail_timeout_seconds(),
        }
    }
}

/// MCP server 配置。
///
/// 默认 disabled，需在 config/local.toml 或环境变量中显式开启。
/// `allowed_origins` 为空时仅允许 localhost（DNS rebinding 防护）。
#[derive(Debug, Clone, Default, Deserialize)]
pub struct McpConfig {
    /// 是否启用 MCP server（默认 false）
    ///
    /// `环境变量：COLOPHON__MCP__ENABLED`
    #[serde(default)]
    pub enabled: bool,
    /// 允许的 Origin 列表（DNS rebinding 防护），空则只允许 localhost
    ///
    /// `环境变量：COLOPHON__MCP__ALLOWED_ORIGINS`
    #[serde(default)]
    pub allowed_origins: Vec<String>,
}

fn default_graceful_shutdown_timeout_seconds() -> u64 {
    30
}

/// M-1: 默认可信代理 — 仅本机
fn default_trusted_proxies() -> Vec<String> {
    vec!["127.0.0.1".to_string(), "::1".to_string()]
}

const EMBEDDED_DEFAULT_CONFIG: &str = include_str!("../../../config/default.toml");

impl AppConfig {
    /// 是否为生产模式（运行时判断，非编译期）
    #[must_use]
    pub fn is_production(&self) -> bool {
        self.runtime.mode.eq_ignore_ascii_case("production")
    }

    /// cookie 是否加 Secure 标记（显式开启或启用任意 TLS 模式时自动为 true）
    #[must_use]
    pub fn cookie_secure(&self) -> bool {
        self.auth.cookie_secure || self.effective_tls().mode != TlsMode::Off
    }

    /// 解析最终生效的 TLS 配置：优先读取 `[tls]`，若为 `off` 且旧 `[acme].enabled = true` 则兼容转换。
    #[must_use]
    pub fn effective_tls(&self) -> TlsConfig {
        if self.tls.mode != TlsMode::Off {
            return self.tls.clone();
        }
        if self.acme.enabled {
            return TlsConfig {
                mode: TlsMode::Acme,
                challenge: AcmeChallenge::TlsAlpn01,
                domains: self.acme.domains.clone(),
                email: self.acme.email.clone(),
                cache_dir: self.acme.cache_dir.clone(),
                production: self.acme.production,
                cert_path: String::new(),
                key_path: String::new(),
                https_port: self.acme.https_port,
                http_port: self.acme.http_port,
            };
        }
        self.tls.clone()
    }

    pub fn load() -> Result<Self> {
        let mut builder = config::Config::builder().add_source(config::File::from_str(
            EMBEDDED_DEFAULT_CONFIG,
            config::FileFormat::Toml,
        ));

        if Path::new("config/default.toml").exists() {
            builder = builder.add_source(config::File::with_name("config/default"));
        }
        if Path::new("config/local.toml").exists() {
            builder = builder.add_source(config::File::with_name("config/local"));
        }

        Ok(builder
            .add_source(config::Environment::with_prefix("COLOPHON").separator("__"))
            .set_default("server.host", "0.0.0.0")?
            .set_default("server.port", 2000)?
            .set_default("server.graceful_shutdown_timeout_seconds", 30)?
            .set_default("database.url", "sqlite://colophon.db?mode=rwc")?
            .set_default("auth.secret", "change-me-in-production-please")?
            .set_default("auth.expires_in_seconds", 900)?
            .set_default("auth.turnstile_secret", "")?
            .set_default("auth.turnstile_site_key", "")?
            .set_default("auth.cookie_secure", false)?
            .set_default("auth.refresh_token_ttl_seconds", 604_800)?
            .set_default("storage.driver", "sqlite")?
            .set_default("storage.upload_dir", "uploads")?
            .set_default("storage.max_upload_size_mb", 10)?
            .set_default("storage.static_dir", "static")?
            .set_default("media.webp_enabled", true)?
            .set_default("media.webp_quality", 75)?
            .set_default("media.webp_max_edge", 2048)?
            .set_default("media.webp_max_concurrent", 1)?
            .set_default("theme.theme_dir", "themes")?
            .set_default("theme.active_theme_fallback", "default")?
            .set_default("theme.default_mode", "system")?
            .set_default("site.site_timezone", "UTC")?
            .set_default("paths.admin_dist_dir", "src/admin/dist")?
            .set_default("runtime.mode", "development")?
            .set_default("webhook.max_concurrency", 5)?
            .set_default("webhook.timeout_seconds", 60)?
            .set_default("mcp.enabled", false)?
            .set_default("mcp.allowed_origins", Vec::<String>::new())?
            .build()?
            .try_deserialize()?)
    }

    pub fn validate(&self) -> Result<()> {
        const UNSAFE_SECRETS: &[&str] = &[
            "colophon-change-me-in-production",
            "change-me-in-production-please",
        ];

        // webp_quality 范围校验
        if self.media.webp_quality > 100 {
            bail!(
                "media.webp_quality 必须在 0-100 之间，当前值: {}",
                self.media.webp_quality
            );
        }

        if !UNSAFE_SECRETS.contains(&self.auth.secret.as_str()) {
            return Ok(());
        }

        // 生产模式必须设置非默认 secret（无绕过选项）
        if self.is_production() {
            bail!("生产环境必须设置 COLOPHON__AUTH__SECRET（不能使用默认值）");
        }

        // 开发模式警告
        tracing::warn!("⚠️  开发模式使用默认 JWT secret。生产环境前请设置 COLOPHON__AUTH__SECRET");
        Ok(())
    }

    pub fn resolve_path(raw: &str) -> Result<PathBuf> {
        let path = Path::new(raw);
        if path.is_absolute() {
            return Ok(path.to_path_buf());
        }

        Ok(std::env::current_dir()?.join(path))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serial_test::serial;

    /// M-7: AuthConfig 应有 refresh_token_ttl_seconds 字段
    /// 默认值应为 604800（7 天），不应硬编码在 handler 中
    #[test]
    #[serial]
    fn security_fix_m7_auth_config_has_refresh_token_ttl() {
        // 确保环境变量不存在，测试默认值
        unsafe {
            std::env::remove_var("COLOPHON__AUTH__REFRESH_TOKEN_TTL_SECONDS");
        }
        let config = AppConfig::load().expect("failed to load config");
        // 字段应存在且有默认值
        let ttl = config.auth.refresh_token_ttl_seconds;
        assert!(
            ttl.is_some(),
            "AuthConfig should have refresh_token_ttl_seconds field"
        );
        assert_eq!(
            ttl.unwrap(),
            604800,
            "refresh_token_ttl_seconds should default to 604800 (7 days)"
        );
    }

    /// M-7: 环境变量应能覆盖 refresh_token_ttl_seconds
    #[test]
    #[serial]
    fn security_fix_m7_refresh_token_ttl_from_env() {
        // 设置环境变量
        unsafe {
            std::env::set_var("COLOPHON__AUTH__REFRESH_TOKEN_TTL_SECONDS", "86400");
        }
        let config = AppConfig::load().expect("failed to load config");
        assert_eq!(
            config.auth.refresh_token_ttl_seconds,
            Some(86400),
            "refresh_token_ttl_seconds should be overridable via env var"
        );
        // 清理
        unsafe {
            std::env::remove_var("COLOPHON__AUTH__REFRESH_TOKEN_TTL_SECONDS");
        }
    }

    /// MCP config 应默认 disabled,allowed_origins 为空
    #[test]
    #[serial]
    fn mcp_config_defaults_to_disabled() {
        // 清理可能的环境变量
        unsafe {
            std::env::remove_var("COLOPHON__MCP__ENABLED");
            std::env::remove_var("COLOPHON__MCP__ALLOWED_ORIGINS");
        }
        let config = AppConfig::load().expect("failed to load config");
        assert!(!config.mcp.enabled, "mcp.enabled should default to false");
        assert!(
            config.mcp.allowed_origins.is_empty(),
            "mcp.allowed_origins should default to empty"
        );
    }

    /// MCP config 应能通过环境变量启用
    #[test]
    #[serial]
    fn mcp_config_enabled_via_env() {
        unsafe {
            std::env::set_var("COLOPHON__MCP__ENABLED", "true");
        }
        let config = AppConfig::load().expect("failed to load config");
        assert!(
            config.mcp.enabled,
            "mcp.enabled should be settable via env var"
        );
        // 清理
        unsafe {
            std::env::remove_var("COLOPHON__MCP__ENABLED");
        }
    }

    #[test]
    #[serial]
    fn tls_config_defaults_to_off_and_http01() {
        let config = AppConfig::load().expect("failed to load config");
        let tls = config.effective_tls();
        assert_eq!(tls.mode, TlsMode::Off);
        assert_eq!(tls.challenge, AcmeChallenge::Http01);
        assert_eq!(tls.https_port, 443);
        assert_eq!(tls.http_port, 80);
        assert!(!config.cookie_secure());
    }

    #[test]
    #[serial]
    fn legacy_acme_enabled_maps_to_tls_alpn01_and_secure_cookie() {
        let mut config = AppConfig::load().expect("failed to load config");
        config.acme.enabled = true;
        config.acme.domains = vec!["blog.example.com".to_string()];
        config.acme.email = "admin@example.com".to_string();

        let tls = config.effective_tls();
        assert_eq!(tls.mode, TlsMode::Acme);
        assert_eq!(tls.challenge, AcmeChallenge::TlsAlpn01);
        assert_eq!(tls.domains, vec!["blog.example.com"]);
        assert!(config.cookie_secure());
    }

    #[test]
    #[serial]
    fn explicit_tls_mode_overrides_legacy_acme_and_sets_secure_cookie() {
        unsafe {
            std::env::set_var("COLOPHON__TLS__MODE", "acme");
            std::env::set_var("COLOPHON__TLS__CHALLENGE", "http-01");
        }
        let config = AppConfig::load().expect("failed to load config");
        unsafe {
            std::env::remove_var("COLOPHON__TLS__MODE");
            std::env::remove_var("COLOPHON__TLS__CHALLENGE");
        }

        let tls = config.effective_tls();
        assert_eq!(tls.mode, TlsMode::Acme);
        assert_eq!(tls.challenge, AcmeChallenge::Http01);
        assert!(config.cookie_secure());
    }
}
