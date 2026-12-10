use axum::{
    http::StatusCode,
    response::{IntoResponse, Response},
};

/// 管理员页面鉴权失败时返回的 401 HTML 页面。
pub const ADMIN_UNAUTHORIZED_HTML: &str = r#"<!DOCTYPE html>
<html lang="zh-CN">
<head><meta charset="UTF-8"><meta name="viewport" content="width=device-width, initial-scale=1.0">
<title>权限不足 — Colophon</title>
<style>
body{font-family:-apple-system,BlinkMacSystemFont,'PingFang SC','Microsoft YaHei',sans-serif;
display:flex;align-items:center;justify-content:center;min-height:100vh;margin:0;
background:#111318;color:#e2e3e8;text-align:center}
h1{font-size:24px;font-weight:700;margin-bottom:8px}
p{font-size:14px;color:#8b8d98;margin-bottom:24px}
a{color:#ff8c52;text-decoration:none;font-weight:500}
a:hover{text-decoration:underline}
</style></head>
<body><div><h1>401 · 权限不足</h1>
<p>当前账号无权访问管理后台。<br>Permission denied. You do not have access to the admin panel.</p>
<a href="/">← 返回首页</a>&nbsp;&nbsp;<a href="/profile">个人中心</a></div>
</body></html>"#;

#[must_use]
pub fn admin_unauthorized_response() -> Response {
    (
        StatusCode::UNAUTHORIZED,
        [(axum::http::header::CONTENT_TYPE, "text/html; charset=utf-8")],
        ADMIN_UNAUTHORIZED_HTML,
    )
        .into_response()
}
