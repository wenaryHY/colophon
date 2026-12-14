use std::sync::Arc;

use crate::{
    shared::{
        auth::AuthUser,
        error::{AppError, AppResult},
        response::{PaginatedResponse, deleted_json},
    },
    state::AppState,
};

use super::{domain::MediaItem, dto::MediaQuery, repository};

const ALLOWED_MIME_TYPES: &[&str] = &[
    "image/jpeg",
    "image/png",
    "image/webp",
    "image/gif",
    "audio/mpeg",
    "audio/ogg",
    "audio/wav",
    "audio/mp4",
    "video/mp4",
    "video/webm",
];

pub async fn upload_limit_mb(state: &AppState) -> AppResult<u64> {
    Ok(
        crate::modules::setting::repository::get_optional_string(&state.pool, "max_upload_size_mb")
            .await?
            .and_then(|v| v.parse().ok())
            .unwrap_or(state.config.storage.max_upload_size_mb),
    )
}

fn classify_file(ext: &str) -> Option<(&'static str, &'static str)> {
    match ext {
        "jpg" | "jpeg" => Some(("image", "image/jpeg")),
        "png" => Some(("image", "image/png")),
        "webp" => Some(("image", "image/webp")),
        "gif" => Some(("image", "image/gif")),
        "mp4" => Some(("video", "video/mp4")),
        "webm" => Some(("video", "video/webm")),
        "mp3" => Some(("audio", "audio/mpeg")),
        "ogg" => Some(("audio", "audio/ogg")),
        "wav" => Some(("audio", "audio/wav")),
        "m4a" => Some(("audio", "audio/mp4")),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn classify_jpg() {
        let (kind, mime) = classify_file("jpg").unwrap();
        assert_eq!(kind, "image");
        assert_eq!(mime, "image/jpeg");
    }

    #[test]
    fn classify_jpeg_alias() {
        let (kind, mime) = classify_file("jpeg").unwrap();
        assert_eq!(kind, "image");
        assert_eq!(mime, "image/jpeg");
    }

    #[test]
    fn classify_png() {
        let (kind, mime) = classify_file("png").unwrap();
        assert_eq!(kind, "image");
        assert_eq!(mime, "image/png");
    }

    #[test]
    fn classify_webp() {
        let (kind, mime) = classify_file("webp").unwrap();
        assert_eq!(kind, "image");
        assert_eq!(mime, "image/webp");
    }

    #[test]
    fn classify_gif() {
        let (kind, mime) = classify_file("gif").unwrap();
        assert_eq!(kind, "image");
        assert_eq!(mime, "image/gif");
    }

    #[test]
    fn classify_mp3() {
        let (kind, mime) = classify_file("mp3").unwrap();
        assert_eq!(kind, "audio");
        assert_eq!(mime, "audio/mpeg");
    }

    #[test]
    fn classify_m4a() {
        let (kind, mime) = classify_file("m4a").unwrap();
        assert_eq!(kind, "audio");
        assert_eq!(mime, "audio/mp4");
    }

    #[test]
    fn classify_unsupported_returns_none() {
        assert!(classify_file("exe").is_none());
        assert!(classify_file("pdf").is_none());
        assert!(classify_file("").is_none());
    }

    #[test]
    fn allowed_mime_types_contains_expected() {
        assert!(ALLOWED_MIME_TYPES.contains(&"image/jpeg"));
        assert!(ALLOWED_MIME_TYPES.contains(&"image/png"));
        assert!(ALLOWED_MIME_TYPES.contains(&"audio/mpeg"));
        assert!(!ALLOWED_MIME_TYPES.contains(&"application/pdf"));
    }
}

pub async fn list_media(
    state: Arc<AppState>,
    query: MediaQuery,
) -> AppResult<PaginatedResponse<MediaItem>> {
    let (page, page_size, offset) = query.pagination().normalized(20, 100);
    let kind = query.kind.as_deref();
    let keyword = query.keyword.as_deref().filter(|k| !k.trim().is_empty());
    let category = query.category.as_deref().filter(|k| !k.trim().is_empty());
    let items =
        repository::list_media(&state.pool, kind, keyword, category, page_size, offset).await?;
    let total = repository::count_media(&state.pool, kind, keyword, category).await?;

    Ok(PaginatedResponse::new(items, page, page_size, total))
}

/// 直接接收原始文件数据的媒体上传（供手动解析 multipart 的 handler 调用）
pub async fn upload_media_raw(
    state: Arc<AppState>,
    auth: &AuthUser,
    original_name: String,
    content_type: Option<String>,
    data: Vec<u8>,
    category: Option<String>,
) -> AppResult<MediaItem> {
    upload_source(
        state,
        auth,
        original_name,
        content_type,
        data,
        category,
        None,
    )
    .await
}

fn policy(state: &AppState) -> String {
    let config = &state.config.media;
    format!(
        "{}:{}:{}",
        config.webp_enabled, config.webp_quality, config.webp_max_edge
    )
}

pub async fn find_source(state: &AppState, hash: &str) -> AppResult<Option<MediaItem>> {
    let id: Option<String> = sqlx::query_scalar(
        "SELECT id FROM media WHERE source_sha256=? AND source_policy=? AND deleted_at IS NULL",
    )
    .bind(hash)
    .bind(policy(state))
    .fetch_optional(&state.pool)
    .await?;
    if let Some(id) = id {
        let media = get_media_item(state, &id).await?;
        if state.storage.exists(&media.storage_path).await? {
            return Ok(Some(media));
        }
        return Err(AppError::Conflict("media missing from storage".into()));
    }
    Ok(None)
}

pub async fn upload_source(
    state: Arc<AppState>,
    auth: &AuthUser,
    original_name: String,
    content_type: Option<String>,
    data: Vec<u8>,
    category: Option<String>,
    source: Option<&str>,
) -> AppResult<MediaItem> {
    let ext = std::path::Path::new(&original_name)
        .extension()
        .and_then(|ext| ext.to_str())
        .map(str::to_lowercase)
        .ok_or_else(|| AppError::BadRequest("file extension is required".into()))?;
    let (kind, expected_mime) =
        classify_file(&ext).ok_or_else(|| AppError::BadRequest("unsupported media type".into()))?;
    let mime_type = content_type
        .filter(|ct| !ct.is_empty())
        .or_else(|| mime_guess::from_ext(&ext).first().map(|m| m.to_string()))
        .unwrap_or_else(|| expected_mime.to_string());

    if !ALLOWED_MIME_TYPES.contains(&mime_type.as_str()) {
        return Err(AppError::BadRequest("mime type is not allowed".into()));
    }

    if mime_type != expected_mime {
        return Err(AppError::BadRequest(
            "mime type does not match file extension".into(),
        ));
    }

    let bytes = data;
    let limit = upload_limit_mb(&state).await?;
    let max_bytes = limit.saturating_mul(1024 * 1024);
    if bytes.len() as u64 > max_bytes {
        return Err(AppError::BadRequest(format!(
            "file exceeds max size of {limit} MB"
        )));
    }

    if let Some(hash) = source
        && let Some(item) = find_source(&state, hash).await?
    {
        return Ok(item);
    }
    let resolved_category =
        super::category::ensure_category_exists_or_resolve(&state, category.as_deref(), &ext)
            .await?;

    let stored_name = format!("{}.{}", uuid::Uuid::new_v4(), ext);
    let relative_storage_path = format!("media/{stored_name}");
    let storage_path = state.storage.save(&bytes, &relative_storage_path).await?;
    let public_url = state.storage.get_public_url(&storage_path);

    // 插入媒体记录
    let size_bytes = i64::try_from(bytes.len()).unwrap_or(i64::MAX);
    let mut tx = state.pool.begin_with("BEGIN IMMEDIATE").await?;
    let media_id = repository::insert_media(
        &mut *tx,
        &auth.id,
        kind,
        &mime_type,
        &original_name,
        &stored_name,
        &storage_path,
        &public_url,
        size_bytes,
        &resolved_category,
    )
    .await?;

    if let Some(hash) = source {
        let changed =
            sqlx::query("UPDATE OR IGNORE media SET source_sha256=?,source_policy=? WHERE id=?")
                .bind(hash)
                .bind(policy(&state))
                .bind(&media_id)
                .execute(&mut *tx)
                .await?;
        if changed.rows_affected() == 0 {
            tx.rollback().await?;
            state.storage.delete(&storage_path).await?;
            return find_source(&state, hash)
                .await?
                .ok_or_else(|| AppError::Conflict("retry upload".into()));
        }
    }
    tx.commit().await?;
    queue_conversion(&state, &media_id, &storage_path, &mime_type, size_bytes).await;
    repository::get_media(&state.pool, &media_id)
        .await?
        .ok_or(AppError::NotFound(media_id))
}

async fn queue_conversion(
    state: &AppState,
    media_id: &str,
    storage_path: &str,
    mime_type: &str,
    size: i64,
) {
    let size = size.unsigned_abs();
    // ── 异步触发 WebP 转换 ──
    // 通过 bounded channel 投递给后台 worker，不阻塞上传响应
    // 跳过条件统一由 converter::should_skip_conversion 判定，
    // 避免 service 与 worker 判断不一致导致记录永久卡在 pending
    if state.config.media.webp_enabled && !super::converter::should_skip_conversion(mime_type, size)
    {
        tracing::debug!(
            media_id = %media_id,
            mime_type = %mime_type,
            "triggering webp conversion for uploaded image"
        );

        // 先标记为 pending
        if let Err(e) = repository::mark_media_pending(&state.pool, media_id).await {
            tracing::warn!(media_id = %media_id, error = %e, "failed to mark media as pending");
        } else if let Some(tx) = state.converter_send.lock().await.as_ref() {
            let job = crate::modules::media::worker::ConversionJob {
                media_id: media_id.to_owned(),
                storage_path: storage_path.to_owned(),
                mime_type: mime_type.to_owned(),
                file_size: size,
            };
            // 非阻塞发送：如果 channel 满了则丢弃（worker 会在启动时扫描 pending 重新入队）
            let _ = tx.try_send(job);

            tracing::info!(
                media_id = %media_id,
                mime_type = %mime_type,
                file_size = size,
                "webp conversion job submitted"
            );
        }
    }
}

pub async fn get_media_item(state: &AppState, id: &str) -> AppResult<MediaItem> {
    repository::get_media(&state.pool, id)
        .await?
        .ok_or(AppError::NotFound(format!("媒体文件 '{id}' 未找到")))
}

pub async fn delete_media(state: Arc<AppState>, id: &str) -> AppResult<serde_json::Value> {
    let media = repository::get_media(&state.pool, id)
        .await?
        .ok_or(AppError::NotFound(format!("媒体文件 '{id}' 未找到")))?;

    state.storage.delete(&media.storage_path).await?;
    let _ = state
        .storage
        .delete(&format!("{}.webp", media.storage_path))
        .await;

    // 兼容清理遗留在本地 upload_dir 的旧文件（如未迁移的历史文件）
    let legacy_path = state.upload_dir.join(&media.storage_path);
    let _ = tokio::fs::remove_file(&legacy_path).await;
    let legacy_webp = state
        .upload_dir
        .join(format!("{}.webp", media.storage_path));
    let _ = tokio::fs::remove_file(&legacy_webp).await;

    repository::delete_media(&state.pool, id).await?;
    deleted_json()
}

pub async fn rename_media(
    state: Arc<AppState>,
    id: &str,
    new_name: &str,
) -> AppResult<serde_json::Value> {
    if new_name.trim().is_empty() {
        return Err(AppError::BadRequest("文件名不能为空".into()));
    }
    repository::get_media(&state.pool, id)
        .await?
        .ok_or(AppError::NotFound(format!("媒体文件 '{id}' 未找到")))?;
    repository::rename_media(&state.pool, id, new_name.trim()).await?;
    Ok(serde_json::json!({ "renamed": true }))
}

pub async fn update_category(
    state: Arc<AppState>,
    id: &str,
    category: Option<&str>,
) -> AppResult<serde_json::Value> {
    repository::get_media(&state.pool, id)
        .await?
        .ok_or(AppError::NotFound(format!("媒体文件 '{id}' 未找到")))?;
    repository::update_media_category(&state.pool, id, category).await?;
    Ok(serde_json::json!({ "updated": true }))
}
