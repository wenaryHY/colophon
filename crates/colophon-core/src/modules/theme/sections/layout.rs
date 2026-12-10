use serde::{Deserialize, Serialize};
use sqlx::SqlitePool;
use utoipa::ToSchema;

use super::SectionBlock;
use crate::{
    modules::setting::repository,
    shared::error::{AppError, AppResult},
};

const HOME_LAYOUT_KEY: &str = "homepage_sections";

#[derive(Debug, Default, Serialize, Deserialize, ToSchema)]
pub struct SectionLayout {
    pub enabled: bool,
    pub blocks: Vec<SectionBlock>,
}

pub async fn load_home_layout(pool: &SqlitePool) -> AppResult<SectionLayout> {
    let Some(value) = repository::get_optional_string(pool, HOME_LAYOUT_KEY).await? else {
        return Ok(SectionLayout::default());
    };
    serde_json::from_str(&value).map_err(|error| AppError::Anyhow(error.into()))
}

pub async fn save_home_layout(pool: &SqlitePool, layout: &SectionLayout) -> AppResult<()> {
    let value = serde_json::to_string(layout).map_err(|error| AppError::Anyhow(error.into()))?;
    repository::upsert(pool, HOME_LAYOUT_KEY, &value).await?;
    Ok(())
}

pub async fn load_page_layout(pool: &SqlitePool, id: &str) -> AppResult<SectionLayout> {
    let (mode, blocks) = sqlx::query_as::<_, (String, String)>(
        "SELECT page_render_mode, blocks FROM posts
         WHERE id = ? AND content_type = 'page' AND deleted_at IS NULL",
    )
    .bind(id)
    .fetch_optional(pool)
    .await?
    .ok_or_else(|| AppError::NotFound("Page not found".into()))?;
    let blocks = serde_json::from_str(&blocks).map_err(|error| AppError::Anyhow(error.into()))?;
    Ok(SectionLayout {
        enabled: mode == "sections",
        blocks,
    })
}

pub async fn save_page_layout(
    pool: &SqlitePool,
    id: &str,
    layout: &SectionLayout,
) -> AppResult<()> {
    let blocks =
        serde_json::to_string(&layout.blocks).map_err(|error| AppError::Anyhow(error.into()))?;
    let result = sqlx::query(
        "UPDATE posts
         SET blocks = ?, page_render_mode = CASE
             WHEN ? THEN 'sections'
             WHEN page_render_mode = 'sections' THEN 'editor'
             ELSE page_render_mode END,
             updated_at = datetime('now')
         WHERE id = ? AND content_type = 'page' AND deleted_at IS NULL",
    )
    .bind(blocks)
    .bind(layout.enabled)
    .bind(id)
    .execute(pool)
    .await?;
    if result.rows_affected() == 0 {
        return Err(AppError::NotFound("Page not found".into()));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn page_sections_do_not_change_the_markdown_body() {
        let pool = sqlx::SqlitePool::connect("sqlite::memory:").await.unwrap();
        sqlx::query("CREATE TABLE posts (id TEXT PRIMARY KEY, content_type TEXT, page_render_mode TEXT, blocks TEXT DEFAULT '[]', content_md TEXT, deleted_at TEXT, updated_at TEXT)")
            .execute(&pool).await.unwrap();
        sqlx::query("INSERT INTO posts (id, content_type, page_render_mode, content_md) VALUES ('page', 'page', 'editor', 'Original markdown'), ('post', 'post', 'editor', 'Blog post')")
            .execute(&pool).await.unwrap();
        let layout = SectionLayout {
            enabled: true,
            blocks: Vec::new(),
        };
        assert!(save_page_layout(&pool, "post", &layout).await.is_err());
        save_page_layout(&pool, "page", &layout).await.unwrap();
        assert!(load_page_layout(&pool, "page").await.unwrap().enabled);
        let body: String = sqlx::query_scalar("SELECT content_md FROM posts WHERE id = 'page'")
            .fetch_one(&pool)
            .await
            .unwrap();
        assert_eq!(body, "Original markdown");
    }

    #[tokio::test]
    async fn homepage_layout_preserves_disabled_blocks() {
        let pool = sqlx::SqlitePool::connect("sqlite::memory:").await.unwrap();
        sqlx::query(
            "CREATE TABLE settings (key TEXT PRIMARY KEY, value TEXT NOT NULL, updated_at TEXT)",
        )
        .execute(&pool)
        .await
        .unwrap();
        let layout: SectionLayout = serde_json::from_value(serde_json::json!({
            "enabled": false,
            "blocks": [{ "type": "hero", "props": { "heading": "Welcome" } }]
        }))
        .unwrap();

        assert!(!load_home_layout(&pool).await.unwrap().enabled);
        save_home_layout(&pool, &layout).await.unwrap();
        let stored = load_home_layout(&pool).await.unwrap();
        assert!(!stored.enabled);
        assert_eq!(stored.blocks[0].props["heading"], "Welcome");
    }
}
