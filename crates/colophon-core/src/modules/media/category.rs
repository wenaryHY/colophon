use std::sync::Arc;

use uuid::Uuid;

use crate::{
    shared::{
        error::{AppError, AppResult},
        response::deleted_json,
        slug::generate_slug,
    },
    state::AppState,
};

use super::{
    category_domain::MediaCategory,
    dto::{CreateMediaCategoryRequest, UpdateMediaCategoryCrudRequest},
};

pub async fn list_categories(state: Arc<AppState>) -> AppResult<Vec<MediaCategory>> {
    Ok(list_categories_repo(&state.pool).await?)
}

pub async fn create_category(
    state: Arc<AppState>,
    body: CreateMediaCategoryRequest,
) -> AppResult<MediaCategory> {
    let name = body.name.trim();
    if name.is_empty() {
        return Err(AppError::BadRequest(
            "media category name is required".into(),
        ));
    }

    let slug = generate_slug(name, body.slug.as_deref());

    if media_category_slug_or_name_exists(&state.pool, &slug, name, None).await? {
        return Err(AppError::Conflict(
            "media category slug or name already exists".into(),
        ));
    }

    let id = insert_category(
        &state.pool,
        name,
        &slug,
        body.description.as_deref(),
        body.icon.as_deref(),
        body.color.as_deref(),
        body.sort_order.unwrap_or(0),
    )
    .await?;

    get_category(&state.pool, &id)
        .await?
        .ok_or(AppError::NotFound("媒体分类未找到".to_string()))
}

pub async fn update_category(
    state: Arc<AppState>,
    id: &str,
    body: UpdateMediaCategoryCrudRequest,
) -> AppResult<MediaCategory> {
    let current = get_category(&state.pool, id)
        .await?
        .ok_or(AppError::NotFound(format!("媒体分类 '{id}' 未找到")))?;

    let name = body.name.unwrap_or(current.name);
    let trimmed_name = name.trim().to_string();
    if trimmed_name.is_empty() {
        return Err(AppError::BadRequest(
            "media category name is required".into(),
        ));
    }

    let old_slug = current.slug;
    let slug = body.slug.as_deref().unwrap_or(&old_slug).trim().to_owned();
    if slug.is_empty() {
        return Err(AppError::BadRequest(
            "media category slug is required".into(),
        ));
    }

    if media_category_slug_or_name_exists(&state.pool, &slug, &trimmed_name, Some(id)).await? {
        return Err(AppError::Conflict(
            "media category slug or name already exists".into(),
        ));
    }

    let updated = MediaCategory {
        name: trimmed_name,
        slug,
        description: body.description.or(current.description),
        icon: body.icon.or(current.icon),
        color: body.color.or(current.color),
        sort_order: body.sort_order.unwrap_or(current.sort_order),
        ..current
    };
    let mut tx = state.pool.begin().await?;
    update_category_repo(&mut *tx, &updated).await?;
    if updated.slug != old_slug {
        sqlx::query(
            "UPDATE media SET category = ?, updated_at = datetime('now') WHERE category = ?",
        )
        .bind(&updated.slug)
        .bind(&old_slug)
        .execute(&mut *tx)
        .await?;
    }
    tx.commit().await?;

    get_category(&state.pool, &updated.id)
        .await?
        .ok_or(AppError::NotFound(format!("媒体分类 '{id}' 未找到")))
}

pub async fn delete_category(state: Arc<AppState>, id: &str) -> AppResult<serde_json::Value> {
    let category = get_category(&state.pool, id)
        .await?
        .ok_or(AppError::NotFound(format!("媒体分类 '{id}' 未找到")))?;
    if [
        "cat_image",
        "cat_audio",
        "cat_video",
        "cat_document",
        "cat_archive",
        "cat_other",
    ]
    .contains(&category.id.as_str())
    {
        return Err(AppError::BadRequest(
            "default media categories cannot be deleted".into(),
        ));
    }

    let mut tx = state.pool.begin().await?;
    sqlx::query("UPDATE media SET category = (SELECT slug FROM media_categories WHERE id = 'cat_other') WHERE category = ?")
        .bind(&category.slug)
        .execute(&mut *tx)
        .await?;

    sqlx::query(
        "UPDATE media_categories
         SET deleted_at = datetime('now'), updated_at = datetime('now')
         WHERE id = ?",
    )
    .bind(&category.id)
    .execute(&mut *tx)
    .await?;

    tx.commit().await?;
    deleted_json()
}

pub async fn ensure_category_exists_or_resolve(
    state: &AppState,
    category: Option<&str>,
    ext: &str,
) -> AppResult<String> {
    if let Some(category) = category.map(str::trim).filter(|v| !v.is_empty()) {
        let exists: i64 =
            sqlx::query_scalar(
                "SELECT COUNT(1) FROM media_categories WHERE (id = ? OR slug = ?) AND deleted_at IS NULL",
            )
                .bind(category)
                .bind(category)
                .fetch_one(&state.pool)
                .await?;
        if exists == 0 {
            return Err(AppError::BadRequest("media category does not exist".into()));
        }
        return Ok(resolve_category_slug(&state.pool, category).await?);
    }

    let inferred = infer_category_by_extension(ext);
    // The built-in category ID remains stable when an administrator edits its slug.
    let slug = sqlx::query_scalar::<_, String>(
        "SELECT slug FROM media_categories WHERE id = ? AND deleted_at IS NULL",
    )
    .bind(format!("cat_{inferred}"))
    .fetch_optional(&state.pool)
    .await?;
    Ok(slug.unwrap_or(inferred))
}

fn infer_category_by_extension(ext: &str) -> String {
    match ext {
        "jpg" | "jpeg" | "png" | "webp" | "gif" | "svg" | "bmp" => "image",
        "mp3" | "ogg" | "wav" | "m4a" | "flac" => "audio",
        "mp4" | "mov" | "avi" | "mkv" | "webm" => "video",
        "pdf" | "doc" | "docx" | "xls" | "xlsx" | "ppt" | "pptx" | "txt" | "md" => "document",
        "zip" | "rar" | "7z" | "tar" | "gz" => "archive",
        _ => "other",
    }
    .to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn infer_image_extensions() {
        for ext in &["jpg", "jpeg", "png", "webp", "gif", "svg", "bmp"] {
            assert_eq!(infer_category_by_extension(ext), "image", "ext={ext}");
        }
    }

    #[test]
    fn infer_audio_extensions() {
        for ext in &["mp3", "ogg", "wav", "m4a", "flac"] {
            assert_eq!(infer_category_by_extension(ext), "audio", "ext={ext}");
        }
    }

    #[test]
    fn infer_video_extensions() {
        for ext in &["mp4", "mov", "avi", "mkv", "webm"] {
            assert_eq!(infer_category_by_extension(ext), "video", "ext={ext}");
        }
    }

    #[test]
    fn infer_document_extensions() {
        for ext in &["pdf", "doc", "docx", "xls", "xlsx", "ppt", "pptx", "txt"] {
            assert_eq!(infer_category_by_extension(ext), "document", "ext={ext}");
        }
    }

    #[test]
    fn infer_archive_extensions() {
        for ext in &["zip", "rar", "7z", "tar", "gz"] {
            assert_eq!(infer_category_by_extension(ext), "archive", "ext={ext}");
        }
    }

    #[test]
    fn infer_unknown_extension_returns_other() {
        assert_eq!(infer_category_by_extension("xyz"), "other");
        assert_eq!(infer_category_by_extension(""), "other");
    }
}

async fn list_categories_repo<'e, E>(executor: E) -> Result<Vec<MediaCategory>, sqlx::Error>
where
    E: sqlx::Executor<'e, Database = sqlx::Sqlite>,
{
    sqlx::query_as::<_, MediaCategory>(
        "SELECT c.*, (SELECT COUNT(*) FROM media WHERE category = c.slug AND deleted_at IS NULL) AS media_count
         FROM media_categories c WHERE c.deleted_at IS NULL
         ORDER BY c.sort_order, c.name",
    )
    .fetch_all(executor)
    .await
}

async fn get_category<'e, E>(executor: E, id: &str) -> Result<Option<MediaCategory>, sqlx::Error>
where
    E: sqlx::Executor<'e, Database = sqlx::Sqlite>,
{
    sqlx::query_as::<_, MediaCategory>(
        "SELECT c.*, (SELECT COUNT(*) FROM media WHERE category = c.slug AND deleted_at IS NULL) AS media_count
         FROM media_categories c WHERE c.deleted_at IS NULL
         AND (c.id = ?1 OR c.slug = ?1) LIMIT 1",
    ).bind(id)
    .fetch_optional(executor)
    .await
}

async fn resolve_category_slug<'e, E>(executor: E, id_or_slug: &str) -> Result<String, sqlx::Error>
where
    E: sqlx::Executor<'e, Database = sqlx::Sqlite>,
{
    sqlx::query_scalar::<_, String>(
        "SELECT slug FROM media_categories WHERE (id = ? OR slug = ?) AND deleted_at IS NULL LIMIT 1",
    )
    .bind(id_or_slug)
    .bind(id_or_slug)
    .fetch_one(executor)
    .await
}

async fn media_category_slug_or_name_exists<'e, E>(
    executor: E,
    slug: &str,
    name: &str,
    exclude_id: Option<&str>,
) -> Result<bool, sqlx::Error>
where
    E: sqlx::Executor<'e, Database = sqlx::Sqlite>,
{
    if let Some(exclude_id) = exclude_id {
        sqlx::query_scalar(
            "SELECT EXISTS(SELECT 1 FROM media_categories WHERE (slug = ? OR name = ?) AND id != ? AND deleted_at IS NULL)",
        )
        .bind(slug)
        .bind(name)
        .bind(exclude_id)
        .fetch_one(executor)
        .await
    } else {
        sqlx::query_scalar(
            "SELECT EXISTS(SELECT 1 FROM media_categories WHERE (slug = ? OR name = ?) AND deleted_at IS NULL)",
        )
        .bind(slug)
        .bind(name)
        .fetch_one(executor)
        .await
    }
}

async fn insert_category<'e, E>(
    executor: E,
    name: &str,
    slug: &str,
    description: Option<&str>,
    icon: Option<&str>,
    color: Option<&str>,
    sort_order: i64,
) -> Result<String, sqlx::Error>
where
    E: sqlx::Executor<'e, Database = sqlx::Sqlite>,
{
    let id = Uuid::new_v4().to_string();
    sqlx::query(
        "INSERT INTO media_categories (id, name, slug, description, icon, color, sort_order)
         VALUES (?, ?, ?, ?, ?, ?, ?)",
    )
    .bind(&id)
    .bind(name)
    .bind(slug)
    .bind(description)
    .bind(icon)
    .bind(color)
    .bind(sort_order)
    .execute(executor)
    .await?;
    Ok(id)
}

async fn update_category_repo<'e, E>(
    executor: E,
    category: &MediaCategory,
) -> Result<(), sqlx::Error>
where
    E: sqlx::Executor<'e, Database = sqlx::Sqlite>,
{
    sqlx::query(
        "UPDATE media_categories
         SET name = ?, slug = ?, description = ?, icon = ?, color = ?, sort_order = ?, updated_at = datetime('now')
         WHERE id = ?",
    )
    .bind(&category.name)
    .bind(&category.slug)
    .bind(&category.description)
    .bind(&category.icon)
    .bind(&category.color)
    .bind(category.sort_order)
    .bind(&category.id)
    .execute(executor)
    .await?;
    Ok(())
}
