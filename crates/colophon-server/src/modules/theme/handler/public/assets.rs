use std::sync::Arc;

use axum::{
    extract::{Path, State},
    http::{HeaderMap, StatusCode, header},
    response::{IntoResponse, Response},
};

use crate::state::AppState;

fn video_response(data: Vec<u8>, mime: &'static str, headers: &HeaderMap) -> Response {
    let len = data.len() as u64;
    let common = [
        (header::CONTENT_TYPE, mime),
        (header::ACCEPT_RANGES, "bytes"),
    ];
    if !headers.contains_key(header::IF_RANGE)
        && let Some(raw) = headers.get(header::RANGE).and_then(|h| h.to_str().ok())
        && !raw.contains(',')
        && let Ok(request) = http_range_header::parse_range_header(raw)
    {
        if len == 0 {
            return StatusCode::RANGE_NOT_SATISFIABLE.into_response();
        }
        if let Ok(ranges) = request.validate(len)
            && let [range] = ranges.as_slice()
        {
            let start = *range.start();
            let end = *range.end();
            let chunk = axum::body::Bytes::from(data)
                .slice(usize::try_from(start).unwrap()..=usize::try_from(end).unwrap());
            return (
                StatusCode::PARTIAL_CONTENT,
                common,
                [(header::CONTENT_RANGE, format!("bytes {start}-{end}/{len}"))],
                chunk,
            )
                .into_response();
        }
        return (
            StatusCode::RANGE_NOT_SATISFIABLE,
            [(header::CONTENT_RANGE, format!("bytes */{len}"))],
        )
            .into_response();
    }
    (common, data).into_response()
}

fn static_mime_type(ext: &str) -> &'static str {
    match ext {
        "css" => "text/css",
        "js" => "application/javascript",
        "png" => "image/png",
        "jpg" | "jpeg" => "image/jpeg",
        "gif" => "image/gif",
        "svg" => "image/svg+xml",
        "webp" => "image/webp",
        "woff" => "font/woff",
        "woff2" => "font/woff2",
        "ttf" => "font/ttf",
        "ico" => "image/x-icon",
        "mp4" => "video/mp4",
        "webm" => "video/webm",
        "mp3" => "audio/mpeg",
        "ogg" => "audio/ogg",
        "wav" => "audio/wav",
        "m4a" => "audio/mp4",
        _ => "application/octet-stream",
    }
}

pub async fn serve_active_static(
    State(state): State<Arc<AppState>>,
    Path((theme_slug, file_path)): Path<(String, String)>,
) -> impl IntoResponse {
    if !is_safe_static_path(&file_path) {
        return (StatusCode::FORBIDDEN, "403 Forbidden").into_response();
    }

    let theme_manifest_path = state.theme_dir.join(&theme_slug).join("theme.toml");
    let has_disk_theme = tokio::fs::metadata(&theme_manifest_path)
        .await
        .is_ok_and(|m| m.is_file());
    if !has_disk_theme && theme_slug != "default" {
        tracing::warn!(
            module = "theme",
            event = "static_theme_slug_invalid",
            theme_slug = %theme_slug,
            "requested static file for non-existent theme slug"
        );
        return (StatusCode::NOT_FOUND, "404 Not Found").into_response();
    }

    let full_path = state
        .theme_dir
        .join(&theme_slug)
        .join("static")
        .join(&file_path);

    let ext = full_path.extension().and_then(|s| s.to_str()).unwrap_or("");
    let mime = static_mime_type(ext);

    let data = match tokio::fs::read(&full_path).await {
        Ok(d) => Some(d),
        Err(_) if theme_slug == "default" => {
            colophon_core::embedded::get_default_theme_static(&file_path)
        }
        Err(_) => None,
    };

    match data {
        Some(d) => {
            let mut resp = (
                [
                    (header::CONTENT_TYPE, mime),
                    (header::CACHE_CONTROL, "public, max-age=31536000, immutable"),
                ],
                d,
            )
                .into_response();
            apply_svg_sandbox_csp_if_svg(&mut resp);
            resp
        }
        None => (StatusCode::NOT_FOUND, "404 Not Found").into_response(),
    }
}

pub async fn serve_upload_static(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Path(file_path): Path<String>,
) -> impl IntoResponse {
    if !is_safe_static_path(&file_path) {
        return (StatusCode::FORBIDDEN, "403 Forbidden").into_response();
    }

    let normalized_key = file_path.replace('\\', "/");
    let full_path = state.upload_dir.join(&normalized_key);
    let ext = full_path.extension().and_then(|s| s.to_str()).unwrap_or("");
    let inline = crate::modules::media::service::inline_mime(ext);
    let mime = inline.unwrap_or("application/octet-stream");

    let accept_header = headers
        .get(header::ACCEPT)
        .and_then(|v| v.to_str().ok())
        .unwrap_or("");
    let supports_webp = accept_header.contains("image/webp");
    if supports_webp && matches!(ext, "jpg" | "jpeg" | "png") {
        let webp_key = format!("{normalized_key}.webp");
        if let Ok(Some(d)) = state.storage.read(&webp_key).await {
            return (
                [
                    (header::CONTENT_TYPE, "image/webp"),
                    (header::CACHE_CONTROL, "public, max-age=31536000, immutable"),
                ],
                d,
            )
                .into_response();
        }
        let webp_disk_path = state.upload_dir.join(&webp_key);
        if let Ok(d) = tokio::fs::read(&webp_disk_path).await {
            return (
                [
                    (header::CONTENT_TYPE, "image/webp"),
                    (header::CACHE_CONTROL, "public, max-age=31536000, immutable"),
                ],
                d,
            )
                .into_response();
        }
    }

    let storage_bytes = state.storage.read(&normalized_key).await.ok().flatten();
    let payload = match storage_bytes {
        Some(d) => Some(d),
        None => tokio::fs::read(&full_path).await.ok(),
    };

    if let Some(d) = payload {
        if mime.starts_with("video/") {
            return video_response(d, mime, &headers);
        }
        let mut resp = (
            [
                (header::CONTENT_TYPE, mime),
                (header::CACHE_CONTROL, "public, max-age=31536000, immutable"),
            ],
            d,
        )
            .into_response();
        if inline.is_none() {
            resp.headers_mut().insert(
                header::CONTENT_DISPOSITION,
                header::HeaderValue::from_static("attachment"),
            );
            resp.headers_mut().insert(
                header::CONTENT_SECURITY_POLICY,
                header::HeaderValue::from_static("sandbox"),
            );
        } else {
            apply_svg_sandbox_csp_if_svg(&mut resp);
        }
        resp
    } else {
        let is_image = matches!(ext, "png" | "jpg" | "jpeg" | "gif" | "svg" | "webp");
        if is_image {
            tracing::warn!(
                module = "theme",
                event = "upload_static_not_found_fallback",
                file_path = %file_path,
                "upload static file missing, returning placeholder image"
            );
            let placeholder = r##"<svg xmlns="http://www.w3.org/2000/svg" width="640" height="360" viewBox="0 0 640 360"><rect width="640" height="360" fill="#f3f4f6"/><g fill="none" stroke="#d1d5db" stroke-width="2"><rect x="180" y="92" width="280" height="176" rx="12"/><path d="M210 236l72-74 52 52 44-40 52 62"/></g><circle cx="262" cy="150" r="16" fill="#d1d5db"/><text x="320" y="300" font-size="18" font-family="sans-serif" text-anchor="middle" fill="#6b7280">Media Not Found</text></svg>"##;
            let mut resp = ([(header::CONTENT_TYPE, "image/svg+xml")], placeholder).into_response();
            apply_svg_sandbox_csp_if_svg(&mut resp);
            return resp;
        }

        (StatusCode::NOT_FOUND, "404 Not Found").into_response()
    }
}

pub async fn serve_plugin_static(
    State(state): State<Arc<AppState>>,
    Path((plugin_slug, file_path)): Path<(String, String)>,
) -> impl IntoResponse {
    if !is_safe_static_path(&file_path) {
        return (StatusCode::FORBIDDEN, "403 Forbidden").into_response();
    }

    let Ok(enabled) = crate::modules::plugin::status::get_enabled_ids(&state.pool).await else {
        return (StatusCode::INTERNAL_SERVER_ERROR).into_response();
    };
    if !enabled.contains(&plugin_slug) {
        return (StatusCode::NOT_FOUND, "404 Not Found").into_response();
    }

    let plugins_dir = if tokio::fs::try_exists("plugins").await.unwrap_or(false) {
        std::path::PathBuf::from("plugins")
    } else {
        std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../plugins")
    };
    let full_path = plugins_dir
        .join(&plugin_slug)
        .join("static")
        .join(&file_path);

    let ext = full_path.extension().and_then(|s| s.to_str()).unwrap_or("");
    let mime = static_mime_type(ext);

    match tokio::fs::read(&full_path).await {
        Ok(d) => {
            let mut resp = (
                [
                    (header::CONTENT_TYPE, mime),
                    (header::CACHE_CONTROL, "public, max-age=31536000, immutable"),
                ],
                d,
            )
                .into_response();
            apply_svg_sandbox_csp_if_svg(&mut resp);
            resp
        }
        Err(_) => (StatusCode::NOT_FOUND, "404 Not Found").into_response(),
    }
}

pub async fn serve_global_static(
    State(state): State<Arc<AppState>>,
    Path(file_path): Path<String>,
) -> impl IntoResponse {
    if !is_safe_static_path(&file_path) {
        return (StatusCode::FORBIDDEN, "403 Forbidden").into_response();
    }

    let full_path = state.static_dir.join(&file_path);

    let ext = full_path.extension().and_then(|s| s.to_str()).unwrap_or("");
    let mime = static_mime_type(ext);

    let data = match tokio::fs::read(&full_path).await {
        Ok(d) => Some(d),
        Err(_) => colophon_core::embedded::get_global_static(&file_path),
    };

    match data {
        Some(d) => {
            let mut resp = (
                [
                    (header::CONTENT_TYPE, mime),
                    (header::CACHE_CONTROL, "public, max-age=31536000, immutable"),
                ],
                d,
            )
                .into_response();
            apply_svg_sandbox_csp_if_svg(&mut resp);
            resp
        }
        None => (StatusCode::NOT_FOUND, "404 Not Found").into_response(),
    }
}

/// L-6: 白名单校验静态文件路径安全性
fn is_safe_static_path(path: &str) -> bool {
    if path.is_empty() {
        return false;
    }

    if path.starts_with('/') || path.starts_with('\\') {
        return false;
    }

    if !path
        .chars()
        .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_' || c == '.' || c == '/')
    {
        return false;
    }

    let mut depth: i32 = 0;
    for component in path.split('/') {
        if component == "." || component.is_empty() {
            continue;
        }
        if component == ".." {
            depth -= 1;
            if depth < 0 {
                return false;
            }
        } else {
            depth += 1;
        }
    }

    depth > 0
}

/// M-4: 对 SVG 响应添加 Content-Security-Policy: sandbox header
fn apply_svg_sandbox_csp_if_svg(response: &mut Response) {
    let is_svg = response
        .headers()
        .get(header::CONTENT_TYPE)
        .and_then(|v| v.to_str().ok())
        .is_some_and(|v| v.starts_with("image/svg+xml"));

    if is_svg {
        response.headers_mut().insert(
            "content-security-policy",
            header::HeaderValue::from_static("sandbox"),
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn security_fix_l6_rejects_dot_dot_traversal() {
        assert!(!is_safe_static_path("../etc/passwd"));
        assert!(!is_safe_static_path("foo/../../../etc/passwd"));
    }

    #[test]
    fn security_fix_l6_rejects_backslash_traversal() {
        assert!(!is_safe_static_path("foo\\..\\..\\etc\\passwd"));
        assert!(!is_safe_static_path("..\\etc\\passwd"));
    }

    #[test]
    fn security_fix_l6_rejects_absolute_path() {
        assert!(!is_safe_static_path("/etc/passwd"));
        assert!(!is_safe_static_path("\\windows\\system32"));
    }

    #[test]
    fn security_fix_l6_rejects_hidden_file_access() {
        assert!(!is_safe_static_path(""));
        assert!(!is_safe_static_path("."));
        assert!(!is_safe_static_path(".."));
    }

    #[test]
    fn security_fix_l6_allows_valid_path() {
        assert!(is_safe_static_path("css/style.css"));
        assert!(is_safe_static_path("js/app.min.js"));
        assert!(is_safe_static_path("images/logo.png"));
        assert!(is_safe_static_path("fonts/roboto-regular.woff2"));
    }

    #[test]
    fn security_fix_l6_rejects_percent_encoded_traversal() {
        assert!(!is_safe_static_path("%2e%2e/etc/passwd"));
        assert!(!is_safe_static_path("%2e%2e%2fetc%2fpasswd"));
    }

    #[test]
    fn security_fix_m4_svg_response_has_csp_sandbox() {
        use axum::response::IntoResponse;

        let mime = "image/svg+xml";
        let data = b"<svg xmlns='http://www.w3.org/2000/svg'><rect/></svg>";
        let mut response = (
            [
                (header::CONTENT_TYPE, mime),
                (header::CACHE_CONTROL, "public, max-age=31536000, immutable"),
            ],
            data.to_vec(),
        )
            .into_response();

        apply_svg_sandbox_csp_if_svg(&mut response);

        let headers = response.headers();
        assert_eq!(
            headers.get(header::CONTENT_TYPE).unwrap().to_str().unwrap(),
            "image/svg+xml",
            "Content-Type should be image/svg+xml"
        );
        assert!(
            headers
                .get("content-security-policy")
                .and_then(|v| v.to_str().ok())
                .map(|v| v.contains("sandbox"))
                .unwrap_or(false),
            "SVG response must include Content-Security-Policy with sandbox directive"
        );
    }

    #[test]
    fn security_fix_m4_non_svg_response_no_sandbox() {
        use axum::response::IntoResponse;

        let mime = "image/png";
        let data = b"\x89PNG\r\n";
        let mut response = (
            [
                (header::CONTENT_TYPE, mime),
                (header::CACHE_CONTROL, "public, max-age=31536000, immutable"),
            ],
            data.to_vec(),
        )
            .into_response();

        apply_svg_sandbox_csp_if_svg(&mut response);

        let headers = response.headers();
        let has_sandbox = headers
            .get("content-security-policy")
            .and_then(|v| v.to_str().ok())
            .map(|v| v.contains("sandbox"))
            .unwrap_or(false);
        assert!(!has_sandbox, "Non-SVG response should not have sandbox CSP");
    }
}
