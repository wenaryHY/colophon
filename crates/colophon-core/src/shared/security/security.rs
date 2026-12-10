use std::{
    collections::HashMap,
    time::{Duration, Instant},
};

#[must_use]
pub fn generate_csp_nonce() -> String {
    use base64::Engine;
    let bytes: [u8; 16] = rand::random();
    base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(bytes)
}

pub const LOGIN_WINDOW: Duration = Duration::from_mins(1);
pub const MAX_LOGIN_ATTEMPTS: u32 = 8;
/// 登录限流器的最大条目数，防止恶意 IP 扫描导致内存无限增长。
pub const MAX_LOGIN_RATE_LIMIT_ENTRIES: usize = 10000;

pub const SECURITY_PROFILE_HEADER: &str = "x-colophon-security-profile";
pub const SECURITY_PROFILE_THEME_HTML: &str = "theme-html";
pub const SECURITY_PROFILE_CUSTOM_HTML: &str = "custom-html";
pub const SECURITY_PROFILE_PREVIEW: &str = "preview";

#[derive(Debug, Default)]
pub struct LoginRateLimiter {
    attempts: HashMap<String, AttemptWindow>,
}

#[derive(Debug)]
struct AttemptWindow {
    count: u32,
    expires_at: Instant,
}

impl LoginRateLimiter {
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    pub fn allow(&mut self, key: String, now: Instant) -> bool {
        self.attempts.retain(|_, window| window.expires_at > now);

        if self.attempts.len() >= MAX_LOGIN_RATE_LIMIT_ENTRIES && !self.attempts.contains_key(&key)
        {
            tracing::warn!(
                "login rate limiter at capacity ({MAX_LOGIN_RATE_LIMIT_ENTRIES} entries), rejecting new key"
            );
            return false;
        }

        self.attempts
            .entry(key)
            .or_insert_with(|| AttemptWindow::new(now))
            .record(now)
    }
}

impl AttemptWindow {
    fn new(now: Instant) -> Self {
        Self {
            count: 0,
            expires_at: now + LOGIN_WINDOW,
        }
    }

    fn record(&mut self, now: Instant) -> bool {
        if self.expires_at <= now {
            self.count = 0;
            self.expires_at = now + LOGIN_WINDOW;
        }
        self.count += 1;
        self.count <= MAX_LOGIN_ATTEMPTS
    }
}
