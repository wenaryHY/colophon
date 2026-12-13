use sha2::{Digest, Sha256};
use std::sync::Arc;

use axum::{
    Json,
    body::Body,
    extract::{Path, Query, State},
    http::header,
};
use multer::Multipart;

use crate::{
    shared::{
        auth::AdminUser,
        error::{AppError, AppResult},
        response::{ApiResponse, PaginatedResponse},
    },
    state::AppState,
};

use super::{
    MediaCategory, category,
    domain::MediaItem,
    dto::{
        CreateMediaCategoryRequest, MediaQuery, RenameMediaRequest, UpdateCategoryRequest,
        UpdateMediaCategoryCrudRequest,
    },
    service,
};

type UploadResponse = ApiResponse<MediaItem>;

#[utoipa::path(
    get,
    path = "/api/v1/admin/media",
    tag = "admin.media",
    params(MediaQuery),
    responses((status = 200, description = "媒体列表", body = ApiResponse<PaginatedResponse<MediaItem>>)),
    security(("jwt" = []))
)]
pub async fn list_media(
    State(state): State<Arc<AppState>>,
    _admin: AdminUser,
    Query(query): Query<MediaQuery>,
) -> AppResult<Json<ApiResponse<PaginatedResponse<MediaItem>>>> {
    Ok(Json(ApiResponse::success(
        service::list_media(state, query).await?,
    )))
}

/// GET /api/v1/admin/media/{id} — 获取单个媒体项详情（含 `conversion_status`）
#[utoipa::path(
    get,
    path = "/api/v1/admin/media/{id}",
    tag = "admin.media",
    params(("id" = String, Path, description = "媒体 ID")),
    responses((status = 200, description = "媒体详情", body = ApiResponse<MediaItem>)),
    security(("jwt" = []))
)]
pub async fn get_media(
    State(state): State<Arc<AppState>>,
    _admin: AdminUser,
    Path(id): Path<String>,
) -> AppResult<Json<ApiResponse<MediaItem>>> {
    let item = if let Some(hash) = id.strip_prefix("sha256-") {
        service::find_source(&state, hash)
            .await?
            .ok_or_else(|| AppError::NotFound(id))?
    } else {
        service::get_media_item(&state, &id).await?
    };
    Ok(Json(ApiResponse::success(item)))
}

/// 流式 multipart 上传：用 multer 边收边解析，不等整个 body 完成
pub async fn upload_media(
    State(state): State<Arc<AppState>>,
    admin: AdminUser,
    req: axum::http::Request<Body>,
) -> AppResult<Json<UploadResponse>> {
    let (parts, body) = req.into_parts();

    let content_type = parts
        .headers
        .get(header::CONTENT_TYPE)
        .and_then(|v| v.to_str().ok())
        .ok_or_else(|| AppError::BadRequest("Missing Content-Type header".into()))?;

    let boundary = extract_multipart_boundary(content_type).ok_or_else(|| {
        AppError::BadRequest("Invalid multipart Content-Type, missing boundary".into())
    })?;

    // 流式 multipart 解析，边收边处理
    let stream = body.into_data_stream();
    let mut multipart = Multipart::new(stream, boundary);

    let mut digest = Sha256::new();
    let mut file_data: Option<Vec<u8>> = None;
    let mut filename: Option<String> = None;
    let mut file_content_type: Option<String> = None;
    let mut category: Option<String> = None;

    while let Some(mut field) = multipart
        .next_field()
        .await
        .map_err(|e| AppError::BadRequest(format!("multipart 解析失败: {e}")))?
    {
        match field.name() {
            Some("file") => {
                // 与旧行为一致：取第一个 file 字段，跳过后续的
                if file_data.is_some() {
                    continue;
                }
                filename = Some(field.file_name().unwrap_or("untitled").to_string());
                file_content_type = field.content_type().map(std::string::ToString::to_string);

                // 流式读取文件内容 chunk，累加并检查大小上限
                let max_bytes = usize::try_from(
                    state
                        .config
                        .storage
                        .max_upload_size_mb
                        .saturating_mul(1024 * 1024),
                )
                .unwrap_or(usize::MAX);
                let mut data = Vec::new();
                while let Some(chunk) = field
                    .chunk()
                    .await
                    .map_err(|e| AppError::BadRequest(format!("文件读取失败: {e}")))?
                {
                    digest.update(&chunk);
                    data.extend_from_slice(&chunk);
                    if data.len() > max_bytes {
                        return Err(AppError::BadRequest(format!(
                            "file exceeds max size of {} MB",
                            state.config.storage.max_upload_size_mb
                        )));
                    }
                }
                file_data = Some(data);
            }
            Some("category") => {
                let bytes = field
                    .bytes()
                    .await
                    .map_err(|e| AppError::BadRequest(format!("category 读取失败: {e}")))?;
                category = String::from_utf8(bytes.to_vec()).ok();
            }
            _ => {
                // 忽略未知字段
            }
        }
    }

    let file_data =
        file_data.ok_or_else(|| AppError::BadRequest("file field is required".into()))?;
    let filename = filename.unwrap_or_else(|| "untitled".to_string());

    let source = check_source(&parts, digest)?;
    let result = service::upload_source(
        state,
        &admin.0,
        filename,
        file_content_type,
        file_data,
        category,
        source.as_deref(),
    )
    .await?;

    Ok(Json(ApiResponse::success(result)))
}

fn extract_multipart_boundary(content_type: &str) -> Option<String> {
    for segment in content_type.split(';') {
        let segment = segment.trim();
        if let Some(boundary) = segment.strip_prefix("boundary=") {
            return Some(boundary.trim_matches('"').to_string());
        }
    }
    None
}

#[utoipa::path(
    delete,
    path = "/api/v1/admin/media/{id}",
    tag = "admin.media",
    params(("id" = String, Path, description = "媒体 ID")),
    responses((status = 200, description = "删除媒体", body = ApiResponse<serde_json::Value>)),
    security(("jwt" = []))
)]
pub async fn delete_media(
    State(state): State<Arc<AppState>>,
    _admin: AdminUser,
    Path(id): Path<String>,
) -> AppResult<Json<ApiResponse<serde_json::Value>>> {
    Ok(Json(ApiResponse::success(
        service::delete_media(state, &id).await?,
    )))
}

#[utoipa::path(
    patch,
    path = "/api/v1/admin/media/{id}",
    tag = "admin.media",
    params(("id" = String, Path, description = "媒体 ID")),
    request_body = RenameMediaRequest,
    responses((status = 200, description = "重命名媒体", body = ApiResponse<serde_json::Value>)),
    security(("jwt" = []))
)]
pub async fn rename_media(
    State(state): State<Arc<AppState>>,
    _admin: AdminUser,
    Path(id): Path<String>,
    Json(body): Json<RenameMediaRequest>,
) -> AppResult<Json<ApiResponse<serde_json::Value>>> {
    Ok(Json(ApiResponse::success(
        service::rename_media(state, &id, &body.name).await?,
    )))
}

#[utoipa::path(
    patch,
    path = "/api/v1/admin/media/{id}/category",
    tag = "admin.media",
    params(("id" = String, Path, description = "媒体 ID")),
    request_body = UpdateCategoryRequest,
    responses((status = 200, description = "更新媒体分类", body = ApiResponse<serde_json::Value>)),
    security(("jwt" = []))
)]
pub async fn update_media_category(
    State(state): State<Arc<AppState>>,
    _admin: AdminUser,
    Path(id): Path<String>,
    Json(body): Json<UpdateCategoryRequest>,
) -> AppResult<Json<ApiResponse<serde_json::Value>>> {
    Ok(Json(ApiResponse::success(
        service::update_category(state, &id, body.category.as_deref()).await?,
    )))
}

#[utoipa::path(
    get,
    path = "/api/v1/admin/media/categories",
    tag = "admin.media",
    responses((status = 200, description = "媒体分类列表", body = ApiResponse<Vec<MediaCategory>>)),
    security(("jwt" = []))
)]
pub async fn list_media_categories(
    State(state): State<Arc<AppState>>,
    _admin: AdminUser,
) -> AppResult<Json<ApiResponse<Vec<MediaCategory>>>> {
    Ok(Json(ApiResponse::success(
        category::list_categories(state).await?,
    )))
}

#[utoipa::path(
    post,
    path = "/api/v1/admin/media/categories",
    tag = "admin.media",
    request_body = CreateMediaCategoryRequest,
    responses((status = 200, description = "创建媒体分类", body = ApiResponse<MediaCategory>)),
    security(("jwt" = []))
)]
pub async fn create_media_category(
    State(state): State<Arc<AppState>>,
    _admin: AdminUser,
    Json(body): Json<CreateMediaCategoryRequest>,
) -> AppResult<Json<ApiResponse<MediaCategory>>> {
    Ok(Json(ApiResponse::success(
        category::create_category(state, body).await?,
    )))
}

#[utoipa::path(
    patch,
    path = "/api/v1/admin/media/categories/{id}",
    tag = "admin.media",
    params(("id" = String, Path, description = "媒体分类 ID")),
    request_body = UpdateMediaCategoryCrudRequest,
    responses((status = 200, description = "更新媒体分类", body = ApiResponse<MediaCategory>)),
    security(("jwt" = []))
)]
pub async fn update_media_category_crud(
    State(state): State<Arc<AppState>>,
    _admin: AdminUser,
    Path(id): Path<String>,
    Json(body): Json<UpdateMediaCategoryCrudRequest>,
) -> AppResult<Json<ApiResponse<MediaCategory>>> {
    Ok(Json(ApiResponse::success(
        category::update_category(state, &id, body).await?,
    )))
}

#[utoipa::path(
    delete,
    path = "/api/v1/admin/media/categories/{id}",
    tag = "admin.media",
    params(("id" = String, Path, description = "媒体分类 ID")),
    responses((status = 200, description = "删除媒体分类", body = ApiResponse<serde_json::Value>)),
    security(("jwt" = []))
)]
pub async fn delete_media_category(
    State(state): State<Arc<AppState>>,
    _admin: AdminUser,
    Path(id): Path<String>,
) -> AppResult<Json<ApiResponse<serde_json::Value>>> {
    Ok(Json(ApiResponse::success(
        category::delete_category(state, &id).await?,
    )))
}

fn check_source(parts: &axum::http::request::Parts, digest: Sha256) -> AppResult<Option<String>> {
    let Some(hash) = parts.headers.get("x-source-sha256") else {
        return Ok(None);
    };
    if parts
        .extensions
        .get::<crate::shared::auth::scopes::Grant>()
        .is_some_and(|g| !g.has("media:read"))
    {
        return Err(AppError::Forbidden);
    }
    let calculated = hex::encode(digest.finalize());
    if calculated.as_bytes() != hash.as_bytes() {
        return Err(AppError::BadRequest("source digest mismatch".into()));
    }
    Ok(Some(calculated))
}
