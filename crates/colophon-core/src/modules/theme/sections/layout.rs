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

#[cfg(test)]
mod tests {
    use super::*;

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
