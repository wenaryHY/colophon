use super::service;
use crate::{
    modules::api_key::service::parse_expiry,
    shared::{
        auth::{AdminUser, scopes::Grant},
        error::{AppError, AppResult},
        response::ApiResponse,
    },
    state::AppState,
};
use axum::{
    Extension, Json,
    extract::{Path, State},
    http::{HeaderMap, StatusCode, header},
    response::{Html, IntoResponse, Response},
};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::sync::Arc;

#[derive(serde::Deserialize)]
pub struct Projection {
    pub fields: Option<String>,
}

pub fn project(data: &mut Value, fields: Option<&str>) -> AppResult<()> {
    let Some(fields) = fields else { return Ok(()) };
    let allowed = [
        "id",
        "title",
        "slug",
        "excerpt",
        "content_type",
        "published_at",
        "created_at",
        "updated_at",
        "author_display_name",
        "category_name",
        "category_id",
    ];
    let mask: std::collections::HashSet<_> = fields.split(',').map(str::trim).collect();
    if !mask.iter().all(|field| allowed.contains(field)) {
        return Err(AppError::BadRequest("unknown summary field".into()));
    }
    if let Some(items) = data["items"].as_array_mut() {
        for item in items {
            if let Some(obj) = item.as_object_mut() {
                obj.retain(|key, _| mask.contains(key.as_str()));
            }
        }
    }
    Ok(())
}

pub fn cached(data: Value, headers: &HeaderMap) -> Response {
    let hash = hex::encode(Sha256::digest(data.to_string()));
    let etag = format!("W/\"{hash}\"");
    let hit = headers
        .get_all(header::IF_NONE_MATCH)
        .iter()
        .filter_map(|v| v.to_str().ok())
        .flat_map(|v| v.split(','))
        .map(str::trim)
        .any(|v| v == "*" || v.trim_start_matches("W/") == &etag[2..]);
    let mut response = if hit {
        StatusCode::NOT_MODIFIED.into_response()
    } else {
        Json(ApiResponse::success(data)).into_response()
    };
    response
        .headers_mut()
        .insert(header::ETAG, etag.parse().expect("hex tag"));
    response.headers_mut().insert(
        header::CACHE_CONTROL,
        "public, max-age=0, must-revalidate".parse().unwrap(),
    );
    response
}

pub async fn private(mut response: Response) -> Response {
    for (key, value) in [
        ("cache-control", "no-store"),
        ("x-robots-tag", "noindex"),
        ("referrer-policy", "no-referrer"),
    ] {
        response
            .headers_mut()
            .insert(key, axum::http::HeaderValue::from_static(value));
    }
    response
}

#[utoipa::path(post,path="/api/v1/admin/posts/{id}/preview-token",params(("id"=String,Path)),responses((status=200,body=serde_json::Value)))]
pub async fn issue(
    State(state): State<Arc<AppState>>,
    admin: AdminUser,
    grant: Option<Extension<Grant>>,
    Path(id): Path<String>,
) -> AppResult<Json<Value>> {
    let token = hex::encode(rand::random::<[u8; 32]>());
    let digest = hex::encode(Sha256::digest(token.as_bytes()));
    let mut tx = state.pool.begin().await?;
    sqlx::query("DELETE FROM preview_tokens WHERE expires<=unixepoch()")
        .execute(&mut *tx)
        .await?;
    sqlx::query("DELETE FROM session_preview_tokens WHERE expires<=unixepoch()")
        .execute(&mut *tx)
        .await?;
    let inserted = if let Some(Extension(grant)) = grant {
        sqlx::query(
            "INSERT INTO preview_tokens (digest,key_id,post_id,revision,expires)
            SELECT ?,?,id,revision,unixepoch()+600 FROM posts
            WHERE id=? AND deleted_at IS NULL AND status='draft' AND content_type='post'",
        )
        .bind(digest)
        .bind(grant.key_id)
        .bind(&id)
        .execute(&mut *tx)
        .await?
    } else {
        sqlx::query("INSERT INTO session_preview_tokens
            SELECT ?,u.id,u.token_version,p.id,p.revision,unixepoch()+600
            FROM posts p JOIN users u ON u.id=? AND u.role='admin' AND u.status='active' AND u.deleted_at IS NULL
            WHERE p.id=? AND p.deleted_at IS NULL AND p.status='draft' AND p.content_type='post'")
            .bind(digest).bind(admin.0.id).bind(&id).execute(&mut *tx).await?
    };
    tx.commit().await?;
    if inserted.rows_affected() != 1 {
        return Err(AppError::NotFound(id));
    }
    Ok(Json(
        json!({"url":format!("/api/v1/preview/{id}#{token}"),"expires_in":600}),
    ))
}

#[utoipa::path(get,path="/api/v1/preview/{id}",params(("id"=String,Path)),responses((status=200,body=serde_json::Value)))]
pub async fn preview(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
    headers: HeaderMap,
) -> AppResult<Response> {
    let Some(auth) = headers.get(header::AUTHORIZATION) else {
        return Ok(Html(r#"<!doctype html><meta charset="utf-8"><title>Colophon preview</title><main>Preview unavailable</main><script>
const token=location.hash.slice(1);history.replaceState(null,"",location.pathname);
if(token)fetch(location.pathname,{headers:{Authorization:"Bearer "+token},credentials:"omit",redirect:"error"}).then(r=>r.ok?r.json():null).then(post=>{if(!post)return;document.title=post.title;const title=document.createElement("h1");title.textContent=post.title;const frame=document.createElement("iframe");frame.sandbox="allow-same-origin";frame.style="width:100%;height:85vh;border:0";frame.srcdoc=post.content_html;document.querySelector("main").replaceChildren(title,frame);});
</script>"#).into_response());
    };
    let token = auth
        .to_str()
        .ok()
        .and_then(|v| v.strip_prefix("Bearer "))
        .ok_or(AppError::Unauthorized)?;
    let hash = hex::encode(Sha256::digest(token.as_bytes()));
    let (revision,expiry):(i64,Option<String>)=sqlx::query_as(
        "SELECT t.revision,k.expires_at FROM preview_tokens t
         JOIN api_keys k ON k.id=t.key_id JOIN users u ON u.id=k.user_id
         WHERE u.role='admin' AND u.status='active' AND u.deleted_at IS NULL
           AND t.digest=?1 AND t.post_id=?2 AND t.expires>unixepoch()
         UNION ALL
         SELECT t.revision,NULL FROM session_preview_tokens t JOIN users u ON u.id=t.user_id
         WHERE u.role='admin' AND u.status='active' AND u.deleted_at IS NULL AND u.token_version=t.token_version
           AND t.digest=?1 AND t.post_id=?2 AND t.expires>unixepoch()")
        .bind(hash).bind(&id).fetch_optional(&state.pool).await?.ok_or(AppError::Unauthorized)?;
    if expiry
        .as_deref()
        .is_some_and(|v| parse_expiry(v).is_none_or(|e| e <= chrono::Utc::now()))
    {
        return Err(AppError::Unauthorized);
    }
    let p = service::get_admin_post(state, &id).await?.post;
    if p.revision != revision || p.deleted_at.is_some() {
        return Err(AppError::Forbidden);
    }
    Ok(Json(json!({"id":id,"title":p.title,"slug":p.slug,"excerpt":p.excerpt,"content_html":p.content_html,"revision":revision})).into_response())
}
