use crate::{shared::error::AppResult, state::AppState};
use axum::{
    body::Body,
    http::{HeaderMap, Method, StatusCode, header},
    response::{IntoResponse, Response},
};
use colophon_core::infra::storage::{
    local::LocalFsStorage,
    traits::{StorageBackend, StreamSource},
};

pub(super) async fn serve(
    state: &AppState,
    key: &str,
    mime: &'static str,
    method: Method,
    headers: &HeaderMap,
) -> AppResult<Response> {
    let mut source = state.storage.open_stream(key).await?;
    // Media stored on disk before a backend switch remains readable.
    if source.is_none() && state.storage.driver_name() != "local" {
        source = LocalFsStorage::new(state.upload_dir.clone(), String::new())
            .open_stream(key)
            .await?;
    }
    let Some(source) = source else {
        return Ok(StatusCode::NOT_FOUND.into_response());
    };
    respond(source, mime, &method, headers).await
}

async fn respond(
    source: StreamSource,
    mime: &'static str,
    method: &Method,
    headers: &HeaderMap,
) -> AppResult<Response> {
    let size = source.size;
    let mut span = 0..size;
    let mut status = StatusCode::OK;
    let mut content_range = None;
    // No entity validators or multipart/byteranges encoder. Ignore conditional
    // and multiple ranges and stream a normal representation in those cases.
    if method == Method::GET
        && !headers.contains_key(header::IF_RANGE)
        && headers.get_all(header::RANGE).iter().count() == 1
        && let Some(raw) = headers.get(header::RANGE).and_then(|h| h.to_str().ok())
        && !raw.contains(',')
        && let Ok(request) = http_range_header::parse_range_header(raw)
    {
        if size > 0
            && let Ok(ranges) = request.validate(size)
            && let [range] = ranges.as_slice()
        {
            span = *range.start()..*range.end() + 1;
            status = StatusCode::PARTIAL_CONTENT;
            content_range = Some(format!("bytes {}-{}/{size}", range.start(), range.end()));
        } else {
            return Ok((
                StatusCode::RANGE_NOT_SATISFIABLE,
                [(header::CONTENT_RANGE, format!("bytes */{size}"))],
                [(header::ACCEPT_RANGES, "bytes")],
            )
                .into_response());
        }
    }
    let length = span.end - span.start;
    let body = if method == Method::HEAD {
        Body::empty()
    } else {
        Body::from_stream(source.stream(span).await?)
    };
    let mut response = (
        status,
        [
            (header::CONTENT_TYPE, mime),
            (header::ACCEPT_RANGES, "bytes"),
        ],
        body,
    )
        .into_response();
    response
        .headers_mut()
        .insert(header::CONTENT_LENGTH, length.into());
    if let Some(value) = content_range {
        response
            .headers_mut()
            .insert(header::CONTENT_RANGE, value.parse().unwrap());
    }
    Ok(response)
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::body::to_bytes;

    #[tokio::test]
    async fn video_file_ranges_and_full_stream() {
        let dir = tempfile::tempdir().unwrap();
        let fs = LocalFsStorage::new(dir.path().into(), String::new());
        let payload: Vec<_> = (0..=255u8).cycle().take(196_611).collect();
        fs.save(&payload, "file.mp4").await.unwrap();
        assert!(fs.open_stream("../file.mp4").await.is_err());
        assert!(fs.open_stream("absent.mp4").await.unwrap().is_none());
        for (raw, expected, partial) in [
            ("bytes=0-0", 0..1, true),
            ("bytes=65531-131077", 65531..131078, true),
            ("bytes=-3", 196608..196611, true),
            ("bytes=196610-", 196610..196611, true),
            ("bytes=196609-999999", 196609..196611, true),
            ("bytes=1-3,7-9", 0..196611, false),
            ("malformed", 0..196611, false),
            ("", 0..196611, false),
        ] {
            let source = fs.open_stream("file.mp4").await.unwrap().unwrap();
            let mut headers = HeaderMap::new();
            if !raw.is_empty() {
                headers.insert(header::RANGE, raw.parse().unwrap());
            }
            let res = respond(source, "video/mp4", &Method::GET, &headers)
                .await
                .unwrap();
            assert_eq!(res.status(), if partial { 206 } else { 200 });
            assert_eq!(
                res.headers()[header::CONTENT_LENGTH],
                expected.len().to_string()
            );
            assert_eq!(res.headers()[header::ACCEPT_RANGES], "bytes");
            assert_eq!(res.headers()[header::CONTENT_TYPE], "video/mp4");
            if partial {
                assert_eq!(
                    res.headers()[header::CONTENT_RANGE],
                    format!("bytes {}-{}/196611", expected.start, expected.end - 1)
                );
            }
            let bytes = to_bytes(res.into_body(), payload.len()).await.unwrap();
            assert_eq!(bytes, &payload[expected]);
        }
    }

    #[tokio::test]
    async fn video_head_and_unsatisfiable_ranges_never_open_body() {
        let mut headers = HeaderMap::new();
        headers.insert(header::RANGE, "bytes=42-".parse().unwrap());
        for size in [0, 42] {
            for method in [Method::HEAD, Method::GET] {
                let source = StreamSource::new(size, |_| async {
                    Err::<futures_util::stream::Empty<_>, _>(
                        crate::shared::error::AppError::Forbidden,
                    )
                });
                let res = respond(source, "video/webm", &method, &headers)
                    .await
                    .unwrap();
                if method == Method::HEAD {
                    assert_eq!(res.status(), 200);
                    assert_eq!(res.headers()[header::CONTENT_LENGTH], size.to_string());
                } else {
                    assert_eq!(res.status(), 416);
                    assert_eq!(
                        res.headers()[header::CONTENT_RANGE],
                        format!("bytes */{size}")
                    );
                }
                assert!(to_bytes(res.into_body(), 0).await.unwrap().is_empty());
            }
        }
    }
}
