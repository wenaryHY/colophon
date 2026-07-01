use anyhow::{bail, Result};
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
    /// 环境变量：COLOPHON__AUTH__REFRESH_TOKEN_TTL_SECONDS
    pub refresh_token_ttl_seconds: Option<u64>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct StorageConfig {
    pub upload_dir: String,
    pub max_upload_size_mb: u64,
    pub static_dir: String,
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

/// MCP server 配置。
///
/// 默认 disabled,需在 config/local.toml 或环境变量中显式开启。
/// `allowed_origins` 为空时仅允许 localhost(DNS rebinding 防护)。
#[derive(Debug, Clone, Deserialize)]
pub struct McpConfig {
    /// 是否启用 MCP server(默认 false)
    #[serde(default)]
    pub enabled: bool,
    /// 允许的 Origin 列表(DNS rebinding 防护),空则只允许 localhost
    #[serde(default)]
    pub allowed_origins: Vec<String>,
}

impl Default for McpConfig {
    fn default() -> Self {
        Self {
            enabled: false,
            allowed_origins: Vec::new(),
        }
    }
}

fn default_graceful_shutdown_timeout_seconds() -> u64 {
    30
}

/// M-1: 默认可信代理 — 仅本机
fn default_trusted_proxies() -> Vec<String> {
    vec!["127.0.0.1".to_string(), "::1".to_string()]
}

impl AppConfig {
    /// 是否为生产模式（运行时判断，非编译期）
    pub fn is_production(&self) -> bool {
        self.runtime.mode.eq_ignore_ascii_case("production")
    }

    /// cookie 是否加 Secure 标记（独立于 runtime.mode，由 COLOPHON__AUTH__COOKIE_SECURE 控制）
    pub fn cookie_secure(&self) -> bool {
        self.auth.cookie_secure
    }

    pub fn load() -> Result<Self> {
        Ok(config::Config::builder()
            .add_source(config::File::with_name("config/default").required(false))
            .add_source(config::File::with_name("config/local").required(false))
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
            .set_default("auth.refresh_token_ttl_seconds", 604800)?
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
        // webp_quality 范围校验
        if self.media.webp_quality > 100 {
            bail!(
                "media.webp_quality 必须在 0-100 之间，当前值: {}",
                self.media.webp_quality
            );
        }

        const UNSAFE_SECRETS: &[&str] = &[
            "colophon-change-me-in-production",
            "change-me-in-production-please",
        ];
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
        std::env::remove_var("COLOPHON__AUTH__REFRESH_TOKEN_TTL_SECONDS");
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
        std::env::set_var("COLOPHON__AUTH__REFRESH_TOKEN_TTL_SECONDS", "86400");
        let config = AppConfig::load().expect("failed to load config");
        assert_eq!(
            config.auth.refresh_token_ttl_seconds,
            Some(86400),
            "refresh_token_ttl_seconds should be overridable via env var"
        );
        // 清理
        std::env::remove_var("COLOPHON__AUTH__REFRESH_TOKEN_TTL_SECONDS");
    }

    /// MCP config 应默认 disabled,allowed_origins 为空
    #[test]
    #[serial]
    fn mcp_config_defaults_to_disabled() {
        // 清理可能的环境变量
        std::env::remove_var("COLOPHON__MCP__ENABLED");
        std::env::remove_var("COLOPHON__MCP__ALLOWED_ORIGINS");
        let config = AppConfig::load().expect("failed to load config");
        assert!(!config.mcp.enabled, "mcp.enabled should default to false");
        assert!(config.mcp.allowed_origins.is_empty(), "mcp.allowed_origins should default to empty");
    }

    /// MCP config 应能通过环境变量启用
    #[test]
    #[serial]
    fn mcp_config_enabled_via_env() {
        std::env::set_var("COLOPHON__MCP__ENABLED", "true");
        let config = AppConfig::load().expect("failed to load config");
        assert!(config.mcp.enabled, "mcp.enabled should be settable via env var");
        // 清理
        std::env::remove_var("COLOPHON__MCP__ENABLED");
    }
}
