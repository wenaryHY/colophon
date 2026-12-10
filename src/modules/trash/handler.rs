use std::sync::Arc;

use axum::{
    Json,
    extract::{Path, Query, State},
};
use serde::Deserialize;

use crate::{
    shared::{auth::AdminUser, error::AppResult, response::ApiResponse},
    state::AppState,
};

use super::service;

#[derive(Deserialize, utoipa::IntoParams)]
pub struct TrashQuery {
    #[serde(rename = "type")]
    pub item_type: Option<String>,
}

/// GET /api/admin/trash
#[utoipa::path(
    get,
    path = "/api/v1/admin/trash",
    tag = "admin.trash",
    params(TrashQuery),
    responses((status = 200, description = "回收站条目列表", body = ApiResponse<Vec<super::domain::TrashItem>>)),
    security(("jwt" = []))
)]
pub async fn list_trash(
    State(state): State<Arc<AppState>>,
    _admin: AdminUser,
    Query(query): Query<TrashQuery>,
) -> AppResult<Json<ApiResponse<Vec<super::domain::TrashItem>>>> {
    let items = service::list_trash(state, query.item_type.as_deref()).await?;
    Ok(Json(ApiResponse::success(items)))
}

/// POST /api/admin/trash/:type/:id/restore
#[utoipa::path(
    post,
    path = "/api/v1/admin/trash/{item_type}/{id}/restore",
    tag = "admin.trash",
    params(
        ("item_type" = String, Path, description = "条目类型"),
        ("id" = String, Path, description = "条目 ID")
    ),
    responses((status = 200, description = "恢复回收站条目", body = ApiResponse<serde_json::Value>)),
    security(("jwt" = []))
)]
pub async fn restore_item(
    State(state): State<Arc<AppState>>,
    _admin: AdminUser,
    Path((item_type, id)): Path<(String, String)>,
) -> AppResult<Json<ApiResponse<serde_json::Value>>> {
    service::restore_item(state, &item_type, &id).await?;
    Ok(Json(ApiResponse::success(
        serde_json::json!({ "restored": true }),
    )))
}

/// DELETE /api/admin/trash/:type/:id
#[utoipa::path(
    delete,
    path = "/api/v1/admin/trash/{item_type}/{id}",
    tag = "admin.trash",
    params(
        ("item_type" = String, Path, description = "条目类型"),
        ("id" = String, Path, description = "条目 ID")
    ),
    responses((status = 200, description = "彻底删除条目", body = ApiResponse<serde_json::Value>)),
    security(("jwt" = []))
)]
pub async fn purge_item(
    State(state): State<Arc<AppState>>,
    _admin: AdminUser,
    Path((item_type, id)): Path<(String, String)>,
) -> AppResult<Json<ApiResponse<serde_json::Value>>> {
    service::purge_item(state, &item_type, &id).await?;
    Ok(Json(ApiResponse::success(
        serde_json::json!({ "purged": true }),
    )))
}

/// POST /api/admin/trash/purge-expired
#[utoipa::path(
    post,
    path = "/api/v1/admin/trash/purge-expired",
    tag = "admin.trash",
    responses((status = 200, description = "清理过期条目", body = ApiResponse<serde_json::Value>)),
    security(("jwt" = []))
)]
pub async fn purge_expired(
    State(state): State<Arc<AppState>>,
    _admin: AdminUser,
) -> AppResult<Json<ApiResponse<serde_json::Value>>> {
    let count = service::purge_expired(state).await?;
    Ok(Json(ApiResponse::success(
        serde_json::json!({ "purged_count": count }),
    )))
}
