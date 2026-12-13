use std::sync::Arc;

use axum::{
    Json,
    extract::{Path, State},
};

use crate::{
    shared::{auth::AdminUser, error::AppResult, response::ApiResponse},
    state::AppState,
};

use super::{
    dto::{ApiKeyListItem, CreateApiKeyRequest, CreateApiKeyResponse, UpdateApiKeyRequest},
    repository, service,
};

/// GET /api/v1/admin/api-keys — 列出当前用户的所有 API Key
#[utoipa::path(
    get,
    path = "/api/v1/admin/api-keys",
    tag = "admin.api_keys",
    responses((status = 200, description = "API Key 列表", body = ApiResponse<Vec<ApiKeyListItem>>)),
    security(("jwt" = []))
)]
pub async fn list_api_keys(
    State(state): State<Arc<AppState>>,
    admin: AdminUser,
) -> AppResult<Json<ApiResponse<Vec<ApiKeyListItem>>>> {
    let keys = repository::list_api_keys_by_user_id(&state.pool, &admin.0.id).await?;
    let items: Vec<ApiKeyListItem> = keys
        .into_iter()
        .map(|k| ApiKeyListItem {
            id: k.id,
            name: k.name,
            key_prefix: k.key_prefix,
            permissions: k.permissions,
            last_used_at: k.last_used_at,
            expires_at: k.expires_at,
            created_at: k.created_at,
        })
        .collect();
    Ok(Json(ApiResponse::success(items)))
}

/// POST /api/v1/admin/api-keys — 创建新的 API Key
#[utoipa::path(
    post,
    path = "/api/v1/admin/api-keys",
    tag = "admin.api_keys",
    request_body = CreateApiKeyRequest,
    responses((status = 200, description = "创建 API Key", body = ApiResponse<CreateApiKeyResponse>)),
    security(("jwt" = []))
)]
pub async fn create_api_key(
    State(state): State<Arc<AppState>>,
    admin: AdminUser,
    Json(body): Json<CreateApiKeyRequest>,
) -> AppResult<Json<ApiResponse<CreateApiKeyResponse>>> {
    let name = body.name.trim();
    if name.is_empty() {
        return Err(crate::shared::error::AppError::BadRequest(
            "api key name is required".into(),
        ));
    }

    let permissions = if body.permissions.trim().is_empty() {
        "read_only"
    } else {
        body.permissions.trim()
    };

    if !matches!(permissions, "read_only" | "read_write")
        && !crate::shared::auth::scopes::valid(permissions)
    {
        return Err(crate::shared::error::AppError::BadRequest(
            "invalid key permission".into(),
        ));
    }
    let expires_at = body
        .expires_at
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty());
    if expires_at.is_some_and(|value| service::parse_expiry(value).is_none()) {
        return Err(crate::shared::error::AppError::BadRequest(
            "invalid key expiration".into(),
        ));
    }

    let (full_key, key_prefix, key_hash) = service::generate_api_key_and_hash();

    let id = repository::insert_api_key(
        &state.pool,
        &admin.0.id,
        name,
        &key_prefix,
        &key_hash,
        permissions,
        expires_at,
    )
    .await?;

    let created = repository::get_api_key_by_id(&state.pool, &id)
        .await?
        .ok_or(crate::shared::error::AppError::NotFound(
            "API密钥未找到".to_string(),
        ))?;

    Ok(Json(ApiResponse::success(CreateApiKeyResponse {
        id: created.id,
        name: created.name,
        key_prefix: created.key_prefix,
        full_key,
        permissions: created.permissions,
        expires_at: created.expires_at,
        created_at: created.created_at,
    })))
}

/// PATCH /api/v1/admin/api-keys/:id — 更新 API Key 名称
#[utoipa::path(
    patch,
    path = "/api/v1/admin/api-keys/{id}",
    tag = "admin.api_keys",
    params(("id" = String, Path, description = "API Key ID")),
    request_body = UpdateApiKeyRequest,
    responses((status = 200, description = "更新 API Key", body = ApiResponse<ApiKeyListItem>)),
    security(("jwt" = []))
)]
pub async fn update_api_key(
    State(state): State<Arc<AppState>>,
    admin: AdminUser,
    Path(id): Path<String>,
    Json(body): Json<UpdateApiKeyRequest>,
) -> AppResult<Json<ApiResponse<ApiKeyListItem>>> {
    require_owner(&state, &id, &admin.0.id).await?;

    if let Some(name) = body.name.as_deref() {
        let name = name.trim();
        if name.is_empty() {
            return Err(crate::shared::error::AppError::BadRequest(
                "api key name cannot be empty".into(),
            ));
        }
        repository::update_api_key_name(&state.pool, &id, name).await?;
    }

    let updated = repository::get_api_key_by_id(&state.pool, &id)
        .await?
        .ok_or(crate::shared::error::AppError::NotFound(
            "API密钥未找到".to_string(),
        ))?;

    Ok(Json(ApiResponse::success(ApiKeyListItem {
        id: updated.id,
        name: updated.name,
        key_prefix: updated.key_prefix,
        permissions: updated.permissions,
        last_used_at: updated.last_used_at,
        expires_at: updated.expires_at,
        created_at: updated.created_at,
    })))
}

/// DELETE /api/v1/admin/api-keys/:id — 撤销 API Key
#[utoipa::path(
    delete,
    path = "/api/v1/admin/api-keys/{id}",
    tag = "admin.api_keys",
    params(("id" = String, Path, description = "API Key ID")),
    responses((status = 200, description = "撤销 API Key", body = ApiResponse<serde_json::Value>)),
    security(("jwt" = []))
)]
pub async fn revoke_api_key(
    State(state): State<Arc<AppState>>,
    admin: AdminUser,
    Path(id): Path<String>,
) -> AppResult<Json<ApiResponse<serde_json::Value>>> {
    require_owner(&state, &id, &admin.0.id).await?;
    repository::delete_api_key(&state.pool, &id).await?;
    Ok(Json(ApiResponse::success(
        serde_json::json!({ "revoked": true }),
    )))
}

async fn require_owner(state: &AppState, id: &str, owner: &str) -> AppResult<()> {
    let key = repository::get_api_key_by_id(&state.pool, id).await?;
    if key.is_some_and(|key| key.user_id == owner) {
        Ok(())
    } else {
        Err(crate::shared::error::AppError::NotFound(
            "API密钥未找到".into(),
        ))
    }
}

#[utoipa::path(get,path="/api/v1/admin/capabilities",responses((status=200,body=serde_json::Value)))]
pub async fn capabilities(
    State(state): State<Arc<AppState>>,
    _admin: AdminUser,
    grant: Option<axum::Extension<crate::shared::auth::scopes::Grant>>,
) -> AppResult<Json<serde_json::Value>> {
    let grant = grant.ok_or(crate::shared::error::AppError::Forbidden)?;
    let site: String = sqlx::query_scalar("SELECT id FROM remote_site")
        .fetch_one(&state.pool)
        .await?;
    Ok(Json(serde_json::json!({"site":site,"scopes":grant.scopes})))
}
