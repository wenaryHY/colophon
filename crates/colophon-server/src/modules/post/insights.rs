//! Admin-only summaries. Never send article bodies or draft counts to public clients.
use std::{collections::BTreeMap, sync::Arc};

use axum::{
    Json,
    extract::{Query, State},
};
use serde::{Deserialize, Serialize};
use utoipa::ToSchema;

use crate::{
    infra::metrics,
    shared::{auth::AdminUser, error::AppResult, response::ApiResponse},
    state::AppState,
};

#[derive(Serialize, ToSchema, sqlx::FromRow)]
pub struct PostLink {
    id: String,
    title: String,
    published_at: Option<String>,
}

#[derive(Serialize, ToSchema)]
pub struct PostOverview {
    total: i64,
    published: i64,
    drafts: i64,
    today: String,
    trend: BTreeMap<String, i64>,
    recent: Vec<PostLink>,
    draft: Option<PostLink>,
}

async fn read_overview(pool: &sqlx::SqlitePool) -> Result<PostOverview, sqlx::Error> {
    let mut tx = pool.begin().await?;
    let (total, published, drafts, today): (i64, i64, i64, String) = sqlx::query_as(
        "SELECT count(*), count(*) FILTER (WHERE status='published'),
                count(*) FILTER (WHERE status='draft'), date('now')
         FROM posts WHERE deleted_at IS NULL AND content_type='post' AND status <> 'trashed'",
    )
    .fetch_one(&mut *tx)
    .await?;
    let trend = sqlx::query_as::<_, (String, i64)>(
        "SELECT date(published_at), count(*) FROM posts
         WHERE deleted_at IS NULL AND content_type='post' AND status <> 'trashed'
           AND status='published' AND published_at >= date(?1, '-89 days')
           AND published_at < date(?1, '+1 day') AND date(published_at) IS NOT NULL
         GROUP BY date(published_at)",
    )
    .bind(&today)
    .fetch_all(&mut *tx)
    .await?
    .into_iter()
    .collect();
    let recent = sqlx::query_as(
        "SELECT id,title,published_at FROM posts
         WHERE deleted_at IS NULL AND content_type='post' AND status <> 'trashed'
           AND status='published' ORDER BY published_at DESC, id LIMIT 5",
    )
    .fetch_all(&mut *tx)
    .await?;
    let draft = sqlx::query_as(
        "SELECT id,title,published_at FROM posts
         WHERE deleted_at IS NULL AND content_type='post' AND status='draft'
         ORDER BY updated_at DESC, id LIMIT 1",
    )
    .fetch_optional(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(PostOverview {
        total,
        published,
        drafts,
        today,
        trend,
        recent,
        draft,
    })
}

/// All active articles, with up to 90 UTC days of publication counts.
#[utoipa::path(get, path="/api/v1/admin/insights/overview", tag="admin.posts",
    responses((status=200, body=ApiResponse<PostOverview>)), security(("jwt"=[])))]
pub async fn overview(
    State(state): State<Arc<AppState>>,
    _admin: AdminUser,
) -> AppResult<Json<ApiResponse<PostOverview>>> {
    Ok(Json(ApiResponse::success(
        read_overview(&state.pool).await?,
    )))
}

#[derive(Deserialize, ToSchema)]
#[serde(rename_all = "lowercase")]
pub enum GroupBy {
    Category,
    Tag,
}

#[derive(Deserialize, utoipa::IntoParams)]
pub struct CountsQuery {
    group: GroupBy,
}

#[derive(Serialize, ToSchema)]
pub struct PostCounts {
    counts: BTreeMap<String, i64>,
}

async fn read_counts(pool: &sqlx::SqlitePool, group: GroupBy) -> Result<PostCounts, sqlx::Error> {
    let statement = match group {
        GroupBy::Category => {
            "SELECT category_id, count(*) FROM posts
            WHERE deleted_at IS NULL AND content_type='post' AND status <> 'trashed'
              AND category_id IS NOT NULL GROUP BY category_id"
        }
        GroupBy::Tag => {
            "SELECT t.tag_id, count(*) FROM posts p JOIN post_tags t ON t.post_id=p.id
            WHERE p.deleted_at IS NULL AND p.content_type='post' AND p.status <> 'trashed'
            GROUP BY t.tag_id"
        }
    };
    let rows = sqlx::query_as::<_, (String, i64)>(statement)
        .fetch_all(pool)
        .await?;
    Ok(PostCounts {
        counts: rows.into_iter().collect(),
    })
}

/// Article counts by taxonomy ID. Unused categories and tags have no entry.
#[utoipa::path(get, path="/api/v1/admin/insights/counts", tag="admin.posts", params(CountsQuery),
    responses((status=200, body=ApiResponse<PostCounts>)), security(("jwt"=[])))]
pub async fn counts(
    State(state): State<Arc<AppState>>,
    _admin: AdminUser,
    Query(query): Query<CountsQuery>,
) -> AppResult<Json<ApiResponse<PostCounts>>> {
    Ok(Json(ApiResponse::success(
        read_counts(&state.pool, query.group).await?,
    )))
}

#[derive(Serialize, ToSchema)]
pub struct RuntimeSample {
    rss_bytes: Option<u64>,
    uptime_seconds: Option<u64>,
    database: bool,
    search: bool,
}

/// Sample the current process and probe the database and full-text index.
#[utoipa::path(get, path="/api/v1/admin/insights/runtime", tag="admin.posts",
    responses((status=200, body=ApiResponse<RuntimeSample>)), security(("jwt"=[])))]
pub async fn runtime(
    State(state): State<Arc<AppState>>,
    _admin: AdminUser,
) -> Json<ApiResponse<RuntimeSample>> {
    let (sample, db) = tokio::join!(
        metrics::process_sample(),
        sqlx::query("SELECT 1").fetch_one(&state.pool)
    );
    let database = db.is_ok();
    let search = database
        && sqlx::query("SELECT rowid FROM posts_fts WHERE posts_fts MATCH 'colophon' LIMIT 1")
            .fetch_optional(&state.pool)
            .await
            .is_ok();
    Json(ApiResponse::success(RuntimeSample {
        rss_bytes: sample.map(|s| s.0).filter(|&bytes| bytes > 0),
        uptime_seconds: sample.map(|s| s.1),
        database,
        search,
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn totals_and_taxonomies_include_all_articles_without_loading_bodies() {
        let pool = sqlx::sqlite::SqlitePoolOptions::new()
            .max_connections(1)
            .connect("sqlite::memory:")
            .await
            .unwrap();
        colophon_core::db::run_migrations(&pool).await.unwrap();
        let empty = read_overview(&pool).await.unwrap();
        assert_eq!(empty.total, 0);
        assert!(empty.draft.is_none());
        sqlx::raw_sql("
            INSERT INTO users(id,username,email,password_hash,display_name) VALUES('u','u','u@site','test','u');
            INSERT INTO categories(id,name,slug) VALUES('c','cat','cat');
            INSERT INTO tags(id,name,slug) VALUES('t','tag','tag');
            WITH RECURSIVE seq(i) AS (SELECT 1 UNION ALL SELECT i+1 FROM seq WHERE i<130)
            INSERT INTO posts(id,slug,title,author_id,category_id,status,published_at,content_type,deleted_at)
            SELECT 'p'||i,'p'||i,'Title','u','c',
                CASE i WHEN 130 THEN 'draft' WHEN 129 THEN 'scheduled' WHEN 128 THEN 'trashed' ELSE 'published' END,
                CASE i WHEN 1 THEN date('now','-90 days') WHEN 2 THEN date('now','-89 days') ELSE date('now') END,
                CASE WHEN i=127 THEN 'page' ELSE 'post' END,
                CASE WHEN i=126 THEN datetime('now') END FROM seq;
            INSERT INTO post_tags SELECT id,'t' FROM posts;
        ").execute(&pool).await.unwrap();
        let overview = read_overview(&pool).await.unwrap();
        assert_eq!(
            (overview.total, overview.published, overview.drafts),
            (127, 125, 1)
        );
        assert_eq!(overview.trend.values().sum::<i64>(), 124);
        assert_eq!(overview.trend.len(), 2);
        assert_eq!(overview.recent.len(), 5);
        assert_eq!(overview.draft.unwrap().id, "p130");
        assert_eq!(
            read_counts(&pool, GroupBy::Category).await.unwrap().counts["c"],
            127
        );
        assert_eq!(
            read_counts(&pool, GroupBy::Tag).await.unwrap().counts["t"],
            127
        );
    }
}
