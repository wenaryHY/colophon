//! 文章修订历史（Post Revisions）
//!
//! 设计要点（详见 `docs/private/post-revisions-analysis-2026-06-08.md`）：
//! - **全量快照**：每条 revision 自包含，回滚无需沿链式 diff 重建。
//! - **存 `content_html`**：RSS feed 等场景需要直接读取，避免回滚时重新渲染。
//! - **FIFO 保留**：数量由 `settings.post_revision_max_count` 控制（`0` 表示不限）。
//! - **回滚可撤销**：回滚前先把当前内容存为一个新 revision，再覆盖当前文章。

pub mod repository;

use serde::Serialize;
use sqlx::{FromRow, SqlitePool};

use crate::shared::error::{AppError, AppResult};

/// 保留版本数的默认值（Ghost 同样默认 10）
pub const DEFAULT_MAX_REVISIONS: i64 = 10;

const SETTING_KEY_MAX_REVISIONS: &str = "post_revision_max_count";

/// 修订快照（含完整正文，仅详情接口返回）
#[derive(Debug, Clone, Serialize, FromRow, utoipa::ToSchema)]
pub struct Revision {
    pub id: String,
    pub post_id: String,
    pub title: String,
    pub content_md: String,
    pub content_html: String,
    pub content_document: Option<String>,
    pub author_id: String,
    pub revision_number: i64,
    pub created_at: String,
}

/// 修订列表项（不含正文全文，避免列表接口一次性加载 10 × 25KB）
#[derive(Debug, Clone, Serialize, utoipa::ToSchema)]
pub struct RevisionSummary {
    pub id: String,
    pub revision_number: i64,
    pub title: String,
    pub author_id: String,
    pub created_at: String,
    pub content_md_length: usize,
    pub content_html_length: usize,
}

/// 文章在变更前的正文快照
#[derive(Debug, Clone, FromRow)]
pub struct PostSnapshot {
    pub title: String,
    pub content_md: String,
    pub content_html: String,
    pub content_document: Option<String>,
}

impl Revision {
    fn to_summary(&self) -> RevisionSummary {
        RevisionSummary {
            id: self.id.clone(),
            revision_number: self.revision_number,
            title: self.title.clone(),
            author_id: self.author_id.clone(),
            created_at: self.created_at.clone(),
            content_md_length: self.content_md.len(),
            content_html_length: self.content_html.len(),
        }
    }
}

/// 读取配置的保留上限；`0` 表示不限制，解析失败时回退到默认值。
pub async fn resolve_max_revisions(pool: &SqlitePool) -> i64 {
    let fallback = DEFAULT_MAX_REVISIONS.to_string();
    let raw =
        crate::modules::setting::repository::get_string(pool, SETTING_KEY_MAX_REVISIONS, &fallback)
            .await
            .unwrap_or(fallback);
    raw.trim().parse::<i64>().unwrap_or(DEFAULT_MAX_REVISIONS)
}

/// 若正文发生变化，记录**变更前**的快照为一个新修订，并修剪超出的旧版本。
pub async fn record_revision_if_content_changed(
    pool: &SqlitePool,
    post_id: &str,
    before: &PostSnapshot,
    after_content_md: &str,
    after_document: Option<&str>,
    author_id: &str,
) -> AppResult<()> {
    if before.content_md == after_content_md && before.content_document.as_deref() == after_document
    {
        return Ok(());
    }
    repository::insert_revision(pool, post_id, before, author_id).await?;
    prune_to_limit(pool, post_id).await
}

/// 列出某文章的修订历史（按时间倒序，不含正文全文）
pub async fn list_revisions(pool: &SqlitePool, post_id: &str) -> AppResult<Vec<RevisionSummary>> {
    let revisions = repository::list_revisions(pool, post_id).await?;
    Ok(revisions.iter().map(Revision::to_summary).collect())
}

/// 获取单个修订详情（含完整正文）
pub async fn get_revision(
    pool: &SqlitePool,
    post_id: &str,
    revision_id: &str,
) -> AppResult<Revision> {
    repository::get_revision(pool, post_id, revision_id)
        .await?
        .ok_or_else(|| AppError::NotFound(format!("修订 '{revision_id}' 未找到")))
}

/// 回滚到指定修订。
///
/// 顺序很重要：先把当前内容存档为一个新 revision（使回滚本身可被再次回滚撤销），
/// 再用目标版本覆盖当前文章，最后修剪超出上限的旧版本。
pub async fn restore_revision(
    pool: &SqlitePool,
    post_id: &str,
    revision_id: &str,
    author_id: &str,
) -> AppResult<()> {
    let revision = get_revision(pool, post_id, revision_id).await?;
    let current = repository::current_snapshot(pool, post_id)
        .await?
        .ok_or_else(|| AppError::NotFound(format!("文章 '{post_id}' 未找到")))?;

    repository::insert_revision(pool, post_id, &current, author_id).await?;
    repository::update_post_content(
        pool,
        post_id,
        &revision.title,
        &revision.content_md,
        &revision.content_html,
        revision.content_document.as_deref(),
    )
    .await?;
    prune_to_limit(pool, post_id).await
}

/// 按配置上限修剪旧版本；上限为 `0` 时不修剪。
async fn prune_to_limit(pool: &SqlitePool, post_id: &str) -> AppResult<()> {
    let max = resolve_max_revisions(pool).await;
    if max <= 0 {
        return Ok(());
    }
    repository::prune_revisions(pool, post_id, max).await?;
    Ok(())
}
