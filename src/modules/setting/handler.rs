use std::collections::HashMap;
use std::sync::Arc;

use axum::{Json, extract::State};

use crate::{
    shared::{auth::AdminUser, error::AppResult, response::ApiResponse},
    state::AppState,
};

use super::{
    dto::{SettingItem, UpdateSettingRequest},
    service,
};

#[utoipa::path(
    get,
    path = "/api/v1/admin/settings",
    tag = "admin.settings",
    responses((status = 200, description = "站点设置列表", body = ApiResponse<Vec<SettingItem>>)),
    security(("jwt" = []))
)]
pub async fn list_settings(
    State(state): State<Arc<AppState>>,
    _admin: AdminUser,
) -> AppResult<Json<ApiResponse<Vec<SettingItem>>>> {
    Ok(Json(ApiResponse::success(
        service::list_settings(state).await?,
    )))
}

#[utoipa::path(
    patch,
    path = "/api/v1/admin/settings",
    tag = "admin.settings",
    request_body = UpdateSettingRequest,
    responses((status = 200, description = "更新站点设置", body = ApiResponse<serde_json::Value>)),
    security(("jwt" = []))
)]
pub async fn update_setting(
    State(state): State<Arc<AppState>>,
    _admin: AdminUser,
    Json(body): Json<UpdateSettingRequest>,
) -> AppResult<Json<ApiResponse<serde_json::Value>>> {
    Ok(Json(ApiResponse::success(
        service::update_setting(state, body).await?,
    )))
}

#[derive(serde::Deserialize, utoipa::ToSchema)]
pub struct BatchUpdateSettingsRequest {
    pub settings: HashMap<String, String>,
}

#[utoipa::path(
    patch,
    path = "/api/v1/admin/settings/batch",
    tag = "admin.settings",
    request_body = BatchUpdateSettingsRequest,
    responses((status = 200, description = "批量更新站点设置", body = ApiResponse<serde_json::Value>)),
    security(("jwt" = []))
)]
pub async fn update_settings_batch(
    State(state): State<Arc<AppState>>,
    _admin: AdminUser,
    Json(body): Json<BatchUpdateSettingsRequest>,
) -> AppResult<Json<ApiResponse<serde_json::Value>>> {
    for (key, value) in &body.settings {
        let req = UpdateSettingRequest {
            key: key.clone(),
            value: value.clone(),
        };
        super::service::update_setting(state.clone(), req).await?;
    }
    state.invalidate_all_caches().await;
    Ok(Json(ApiResponse::success(
        serde_json::json!({ "updated": true }),
    )))
}
