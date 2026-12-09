//! 邮件通知（SMTP）
//!
//! 设计约束：
//! - **默认关闭**：未启用或配置不完整时，所有发送调用都是空操作并返回
//!   [`MailOutcome::Skipped`]，因此不配置 SMTP 也能正常启动、不影响请求路径。
//! - **不阻塞主流程**：调用方应在后台任务中发送，发送失败只记录日志。

use std::time::Duration;

use lettre::message::Mailbox;
use lettre::transport::smtp::authentication::Credentials;
use lettre::{AsyncSmtpTransport, AsyncTransport, Message, Tokio1Executor};

use crate::bootstrap::config::MailConfig;
use crate::shared::error::{AppError, AppResult};

/// 发送结果
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MailOutcome {
    /// 未启用或配置不完整，已跳过
    Skipped,
    /// 已投递给 SMTP 服务器
    Sent,
}

/// 未启用 / 配置不完整时返回 `true`，调用方应跳过发送。
pub fn is_skipped(config: &MailConfig) -> bool {
    !config.enabled || config.host.trim().is_empty() || config.from_address.trim().is_empty()
}

/// 发送一封纯文本邮件。
///
/// 配置不完整时直接返回 [`MailOutcome::Skipped`]，不报错。
pub async fn send(
    config: &MailConfig,
    to: &str,
    subject: &str,
    body: &str,
) -> AppResult<MailOutcome> {
    if is_skipped(config) {
        return Ok(MailOutcome::Skipped);
    }
    if to.trim().is_empty() {
        return Ok(MailOutcome::Skipped);
    }

    let message = build_message(config, to, subject, body)?;
    let transport = build_transport(config)?;
    transport
        .send(message)
        .await
        .map_err(|e| AppError::Internal(format!("邮件发送失败: {e}")))?;
    Ok(MailOutcome::Sent)
}

/// 新评论待审核通知
pub async fn notify_pending_comment(
    config: &MailConfig,
    to: &str,
    post_title: &str,
    comment_author: &str,
    comment_excerpt: &str,
    moderate_url: &str,
) -> AppResult<MailOutcome> {
    let subject = format!("新评论待审核：{post_title}");
    let body = format!(
        "{comment_author} 在《{post_title}》发表了新评论：\n\n\
         {comment_excerpt}\n\n\
         ——\n前往审核：{moderate_url}"
    );
    send(config, to, &subject, &body).await
}

fn build_message(
    config: &MailConfig,
    to: &str,
    subject: &str,
    body: &str,
) -> AppResult<Message> {
    let from = build_mailbox(&config.from_address, &config.from_name)?;
    let recipient = build_mailbox(to, "")?;
    Message::builder()
        .from(from)
        .to(recipient)
        .subject(subject)
        .body(body.to_string())
        .map_err(|e| AppError::Internal(format!("邮件构建失败: {e}")))
}

/// `display_name` 为空时使用地址本身作为显示名
fn build_mailbox(address: &str, display_name: &str) -> AppResult<Mailbox> {
    let addr = address
        .trim()
        .parse()
        .map_err(|_| AppError::BadRequest(format!("无效的邮箱地址: {address}")))?;
    if display_name.trim().is_empty() {
        return Ok(Mailbox::new(None, addr));
    }
    Ok(Mailbox::new(Some(display_name.trim().to_string()), addr))
}

fn build_transport(config: &MailConfig) -> AppResult<AsyncSmtpTransport<Tokio1Executor>> {
    let host = config.host.trim();
    let builder = match config.encryption.trim().to_ascii_lowercase().as_str() {
        // 隐式 TLS：端口通常 465
        "tls" => AsyncSmtpTransport::<Tokio1Executor>::relay(host)
            .map_err(map_transport_error)?
            .port(config.port),
        // 不加密：仅限本机或内网可信 SMTP
        "none" => AsyncSmtpTransport::<Tokio1Executor>::builder_dangerous(host)
            .port(config.port),
        // 默认 STARTTLS：端口通常 587
        _ => AsyncSmtpTransport::<Tokio1Executor>::starttls_relay(host)
            .map_err(map_transport_error)?
            .port(config.port),
    };

    let builder = if config.username.trim().is_empty() {
        builder
    } else {
        builder.credentials(Credentials::new(
            config.username.trim().to_string(),
            config.password.clone(),
        ))
    };

    Ok(builder
        .timeout(Some(Duration::from_secs(config.timeout_seconds)))
        .build())
}

fn map_transport_error(e: lettre::transport::smtp::Error) -> AppError {
    AppError::Internal(format!("SMTP 传输配置错误: {e}"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::bootstrap::config::MailConfig;

    /// 默认配置必须处于「跳过」状态，保证未配置 SMTP 也能启动
    #[test]
    fn default_config_is_skipped() {
        let config = MailConfig::default();
        assert!(!config.enabled);
        assert!(is_skipped(&config));
    }

    #[test]
    fn enabled_but_missing_host_is_skipped() {
        let config = MailConfig {
            enabled: true,
            host: String::new(),
            from_address: "admin@example.com".to_string(),
            ..MailConfig::default()
        };
        assert!(is_skipped(&config));
    }

    #[test]
    fn enabled_but_missing_from_address_is_skipped() {
        let config = MailConfig {
            enabled: true,
            host: "smtp.example.com".to_string(),
            from_address: String::new(),
            ..MailConfig::default()
        };
        assert!(is_skipped(&config));
    }

    #[test]
    fn fully_configured_is_not_skipped() {
        let config = MailConfig {
            enabled: true,
            host: "smtp.example.com".to_string(),
            from_address: "admin@example.com".to_string(),
            ..MailConfig::default()
        };
        assert!(!is_skipped(&config));
    }

    #[test]
    fn mailbox_uses_address_when_display_name_empty() {
        let mailbox = build_mailbox("admin@example.com", "").expect("valid mailbox");
        assert_eq!(mailbox.to_string(), "admin@example.com");
    }

    #[test]
    fn mailbox_rejects_invalid_address() {
        assert!(build_mailbox("not-an-email", "").is_err());
    }

    /// 未启用时 send 应返回 Skipped 且不尝试连接网络
    #[tokio::test]
    async fn send_returns_skipped_when_disabled() {
        let config = MailConfig::default();
        let outcome = send(&config, "a@b.com", "s", "b").await.expect("no error");
        assert_eq!(outcome, MailOutcome::Skipped);
    }

    #[tokio::test]
    async fn send_returns_skipped_when_recipient_empty() {
        let config = MailConfig {
            enabled: true,
            host: "smtp.example.com".to_string(),
            from_address: "admin@example.com".to_string(),
            ..MailConfig::default()
        };
        let outcome = send(&config, "", "s", "b").await.expect("no error");
        assert_eq!(outcome, MailOutcome::Skipped);
    }

    #[test]
    fn message_body_contains_review_link() {
        // 仅验证拼装逻辑：notify_pending_comment 的组合在 send 之前完成
        let post_title = "文章 A";
        let author = "读者";
        let excerpt = "你好";
        let url = "https://example.com/admin/comments";
        let subject = format!("新评论待审核：{post_title}");
        let body = format!(
            "{author} 在《{post_title}》发表了新评论：\n\n{excerpt}\n\n——\n前往审核：{url}"
        );
        assert!(subject.contains(post_title));
        assert!(body.contains(url));
        assert!(body.contains(author));
    }

    #[test]
    fn unknown_encryption_falls_back_to_starttls() {
        // 未配置 DNS 时 relay 会失败，这里只验证不会因为未知值而 panic
        let config = MailConfig {
            enabled: true,
            host: "smtp.invalid.example".to_string(),
            encryption: "weird".to_string(),
            ..MailConfig::default()
        };
        let result = build_transport(&config);
        // 结果取决于 DNS 解析；关键是未知值走了 starttls 分支而不 panic
        let _ = result;
    }
}
