//! Restore the live `SQLite` database without replacing its file underneath
//! `SQLx` or the separate read-only video pool.
use std::{
    path::{Path, PathBuf},
    sync::Arc,
};

use libsqlite3_sys as ffi;
use sqlx::{
    SqlitePool,
    sqlite::{LockedSqliteHandle, SqliteConnectOptions, SqlitePoolOptions},
};
use tokio::{fs, sync::Mutex};

use crate::{
    modules::setup,
    shared::error::{AppError, AppResult},
    state::AppState,
};

static RESTORE: Mutex<()> = Mutex::const_new(());

pub(super) async fn apply(
    state: Arc<AppState>,
    database: Vec<u8>,
    media: Vec<(PathBuf, Vec<u8>)>,
) -> AppResult<PathBuf> {
    // Keep cleanup and cache refresh running even if the uploader disconnects.
    tokio::spawn(async move {
        let _guard = RESTORE.lock().await;
        let dir = state.backup_root_dir();
        fs::create_dir_all(&dir).await?;
        let path = dir.join(format!("restore-{}.db", uuid::Uuid::new_v4()));
        let result = async {
            fs::write(&path, database).await?;
            let source = SqlitePoolOptions::new()
                .max_connections(1)
                .connect_with(SqliteConnectOptions::new().filename(&path).read_only(true))
                .await
                .map_err(|e| AppError::BadRequest(format!("无法打开备份数据库: {e}")))?;
            let result = restore(&state, &source, media).await;
            source.close().await;
            result
        }
        .await;
        let _ = fs::remove_file(path).await;
        result
    })
    .await
    .map_err(|e| AppError::Internal(format!("database restore task failed: {e}")))?
}

async fn restore(
    state: &AppState,
    source: &SqlitePool,
    media: Vec<(PathBuf, Vec<u8>)>,
) -> AppResult<PathBuf> {
    let integrity: String = sqlx::query_scalar("PRAGMA integrity_check")
        .fetch_one(source)
        .await
        .map_err(|e| AppError::BadRequest(format!("备份数据库完整性检查失败: {e}")))?;
    if integrity != "ok" {
        return Err(AppError::BadRequest("备份数据库损坏".into()));
    }
    let snapshot = setup::repository::load_snapshot(source)
        .await
        .map_err(|e| AppError::BadRequest(format!("无法读取备份站点信息: {e}")))?;
    let previous = safety_copy(&state.pool, &state.db_path).await?;
    for (path, data) in media {
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent).await?;
        }
        fs::write(&path, data).await?;
    }

    let mut src = source.acquire().await?;
    let mut dest = state.pool.acquire().await?;
    tokio::task::spawn_blocking(move || -> AppResult<()> {
        let runtime = tokio::runtime::Handle::current();
        let mut from = runtime.block_on(src.lock_handle())?;
        let mut to = runtime.block_on(dest.lock_handle())?;
        copy_pages(&mut to, &mut from)
    })
    .await
    .map_err(|e| AppError::Internal(format!("SQLite restore task failed: {e}")))??;

    *state.site_url.write().await = snapshot.site_url;
    *state.admin_url.write().await = snapshot.admin_url;
    *state.setup_stage.write().await = snapshot.stage;
    state.invalidate_all_caches().await;
    Ok(previous)
}

async fn safety_copy(pool: &SqlitePool, path: &Path) -> AppResult<PathBuf> {
    // A plain file copy misses committed data still in the WAL. Only the
    // offline safety copy is renamed, never the live database or its sidecars.
    let previous = path.with_extension("db.bak");
    let staging = path.with_extension(format!("{}.bak", uuid::Uuid::new_v4()));
    let result: AppResult<()> = async {
        sqlx::query("VACUUM INTO ?")
            .bind(staging.to_string_lossy().as_ref())
            .execute(pool)
            .await?;
        fs::rename(&staging, &previous).await?;
        Ok(())
    }
    .await;
    if result.is_err() {
        let _ = fs::remove_file(staging).await;
    }
    result?;
    Ok(previous)
}

fn copy_pages(to: &mut LockedSqliteHandle<'_>, from: &mut LockedSqliteHandle<'_>) -> AppResult<()> {
    // SAFETY: two distinct SQLx connections stay exclusively locked on this
    // blocking thread. Both handles and the static database names outlive
    // the backup. Always finish once after successful init, even on errors.
    let backup = unsafe {
        ffi::sqlite3_backup_init(
            to.as_raw_handle().as_ptr(),
            c"main".as_ptr(),
            from.as_raw_handle().as_ptr(),
            c"main".as_ptr(),
        )
    };
    if backup.is_null() {
        return Err(AppError::Internal("无法开始 SQLite 还原".into()));
    }
    // SAFETY: the backup handle is live here. A single step copies all pages
    // in one transaction. Finish rolls back an incomplete transfer.
    let (step, finish) = unsafe {
        let step = ffi::sqlite3_backup_step(backup, -1);
        (step, ffi::sqlite3_backup_finish(backup))
    };
    if step != ffi::SQLITE_DONE || finish != ffi::SQLITE_OK {
        return Err(AppError::Internal(format!(
            "SQLite 还原未完成 ({step}, {finish})"
        )));
    }
    Ok(())
}
