//! 修订历史的数据库访问层

use sqlx::SqlitePool;

use super::{PostSnapshot, Revision};

/// 插入一条修订快照，版本号按文章独立递增
pub async fn insert_revision(
    pool: &SqlitePool,
    post_id: &str,
    snapshot: &PostSnapshot,
    author_id: &str,
) -> Result<(), sqlx::Error> {
    let id = uuid::Uuid::new_v4().to_string();
    let revision_number = next_revision_number(pool, post_id).await?;

    sqlx::query(
        r"INSERT INTO post_revisions
           (id, post_id, title, content_md, content_html, content_document, author_id, revision_number)
           VALUES (?, ?, ?, ?, ?, ?, ?, ?)",
    )
    .bind(&id)
    .bind(post_id)
    .bind(&snapshot.title)
    .bind(&snapshot.content_md)
    .bind(&snapshot.content_html)
    .bind(&snapshot.content_document)
    .bind(author_id)
    .bind(revision_number)
    .execute(pool)
    .await?;
    Ok(())
}

/// 下一个版本号（每篇文章独立递增，从 1 开始）
async fn next_revision_number(pool: &SqlitePool, post_id: &str) -> Result<i64, sqlx::Error> {
    let max: Option<i64> =
        sqlx::query_scalar("SELECT MAX(revision_number) FROM post_revisions WHERE post_id = ?")
            .bind(post_id)
            .fetch_one(pool)
            .await?;
    Ok(max.unwrap_or(0) + 1)
}

/// 列出某文章的修订（最新在前）
pub async fn list_revisions(
    pool: &SqlitePool,
    post_id: &str,
) -> Result<Vec<Revision>, sqlx::Error> {
    sqlx::query_as::<_, Revision>(
        r"SELECT id, post_id, title, content_md, content_html, content_document,
                  author_id, revision_number, created_at
           FROM post_revisions
           WHERE post_id = ?
           ORDER BY revision_number DESC",
    )
    .bind(post_id)
    .fetch_all(pool)
    .await
}

/// 获取单个修订（同时校验其归属的文章，防止跨文章访问）
pub async fn get_revision(
    pool: &SqlitePool,
    post_id: &str,
    revision_id: &str,
) -> Result<Option<Revision>, sqlx::Error> {
    sqlx::query_as::<_, Revision>(
        r"SELECT id, post_id, title, content_md, content_html, content_document,
                  author_id, revision_number, created_at
           FROM post_revisions
           WHERE id = ? AND post_id = ?",
    )
    .bind(revision_id)
    .bind(post_id)
    .fetch_optional(pool)
    .await
}

/// FIFO 修剪：只保留最新的 `keep` 条
pub async fn prune_revisions(
    pool: &SqlitePool,
    post_id: &str,
    keep: i64,
) -> Result<(), sqlx::Error> {
    sqlx::query(
        r"DELETE FROM post_revisions
           WHERE post_id = ?
             AND id NOT IN (
               SELECT id FROM post_revisions
               WHERE post_id = ?
               ORDER BY revision_number DESC
               LIMIT ?
             )",
    )
    .bind(post_id)
    .bind(post_id)
    .bind(keep)
    .execute(pool)
    .await?;
    Ok(())
}

/// 读取文章当前的标题与正文（回滚前用于存档当前状态）
pub async fn current_snapshot(
    pool: &SqlitePool,
    post_id: &str,
) -> Result<Option<PostSnapshot>, sqlx::Error> {
    sqlx::query_as::<_, PostSnapshot>(
        "SELECT title, content_md, content_html, content_document FROM posts WHERE id = ?",
    )
    .bind(post_id)
    .fetch_optional(pool)
    .await
}

/// 覆盖文章标题与正文（回滚用）
pub async fn update_post_content(
    pool: &SqlitePool,
    post_id: &str,
    title: &str,
    content_md: &str,
    content_html: &str,
    content_document: Option<&str>,
) -> Result<(), sqlx::Error> {
    sqlx::query(
        r"UPDATE posts
           SET title = ?, content_md = ?, content_html = ?, content_document = ?, updated_at = datetime('now')
           WHERE id = ?",
    )
    .bind(title)
    .bind(content_md)
    .bind(content_html)
    .bind(content_document)
    .bind(post_id)
    .execute(pool)
    .await?;
    Ok(())
}
