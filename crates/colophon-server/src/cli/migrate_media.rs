//! `colophon migrate-media` 命令：在 `SQLite` BLOB、本地目录和 S3 之间平滑迁移媒体文件。

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::str::FromStr;

use anyhow::{Context, Result, bail, ensure};
use sqlx::SqlitePool;
use sqlx::sqlite::{SqliteConnectOptions, SqliteJournalMode, SqlitePoolOptions};

use colophon_core::config::{AppConfig, StorageDriver};
use colophon_core::infra::storage::build_storage_backend_for_driver;
use colophon_core::infra::storage::traits::StorageBackend;

#[derive(Debug, Clone, Copy, Default)]
pub struct MigrateOptions {
    pub dry_run: bool,
    pub overwrite: bool,
    pub delete_source: bool,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct MigrateSummary {
    pub discovered: usize,
    pub migrated: usize,
    pub skipped: usize,
    pub missing: usize,
    pub deleted_source: usize,
    pub urls_updated: usize,
}

pub async fn run(
    from: StorageDriver,
    to: StorageDriver,
    database: PathBuf,
    upload_dir: PathBuf,
    opts: MigrateOptions,
) -> Result<()> {
    if from == to {
        bail!("源存储驱动与目标存储驱动相同，无需迁移");
    }

    let abs_db = resolve_path(&database)?;
    if !tokio::fs::try_exists(&abs_db).await? {
        bail!("数据库文件不存在: {}", abs_db.display());
    }
    let abs_upload_dir = resolve_path(&upload_dir)?;

    let db_url = format!(
        "sqlite://{}?mode=rwc",
        abs_db.to_string_lossy().replace('\\', "/")
    );
    let connect_opts = SqliteConnectOptions::from_str(&db_url)?
        .journal_mode(SqliteJournalMode::Wal)
        .busy_timeout(std::time::Duration::from_secs(5));
    let pool = SqlitePoolOptions::new()
        .max_connections(2)
        .connect_with(connect_opts)
        .await
        .context("无法连接 SQLite 数据库")?;
    colophon_core::db::run_migrations(&pool)
        .await
        .context("数据库迁移失败")?;

    let config = tokio::task::spawn_blocking(AppConfig::load)
        .await
        .map_err(|e| anyhow::anyhow!("读取配置线程异常: {e}"))?
        .context("无法加载 Colophon 配置")?;
    let source = build_storage_backend_for_driver(
        from,
        &config.storage,
        pool.clone(),
        abs_upload_dir.clone(),
    )
    .await
    .map_err(|e| anyhow::anyhow!("初始化源存储后端失败: {e}"))?;
    let target =
        build_storage_backend_for_driver(to, &config.storage, pool.clone(), abs_upload_dir)
            .await
            .map_err(|e| anyhow::anyhow!("初始化目标存储后端失败: {e}"))?;

    let summary = migrate_between_backends(&pool, source.as_ref(), target.as_ref(), opts).await?;

    println!(
        "[colophon migrate-media] {} -> {} | dry_run={} | discovered={} migrated={} skipped={} missing={} deleted_source={} urls_updated={}",
        source.driver_name(),
        target.driver_name(),
        opts.dry_run,
        summary.discovered,
        summary.migrated,
        summary.skipped,
        summary.missing,
        summary.deleted_source,
        summary.urls_updated,
    );

    Ok(())
}

pub async fn migrate_between_backends(
    pool: &SqlitePool,
    source: &dyn StorageBackend,
    target: &dyn StorageBackend,
    opts: MigrateOptions,
) -> Result<MigrateSummary> {
    let mut keys = BTreeSet::new();

    for key in source
        .list_keys("media")
        .await
        .map_err(|e| anyhow::anyhow!("列举源存储对象失败: {e}"))?
    {
        keys.insert(key);
    }

    let db_rows: Vec<(String, String, String)> = sqlx::query_as(
        "SELECT id, storage_path, public_url FROM media WHERE deleted_at IS NULL ORDER BY created_at ASC",
    )
    .fetch_all(pool)
    .await
    .context("读取 media 表失败")?;

    for (_, storage_path, _) in &db_rows {
        let normalized = storage_path.trim_start_matches('/').replace('\\', "/");
        if !normalized.is_empty() {
            let webp_key = format!("{normalized}.webp");
            if source
                .exists(&webp_key)
                .await
                .map_err(|e| anyhow::anyhow!("检查 WebP 衍生文件失败: {e}"))?
            {
                keys.insert(webp_key);
            }
            keys.insert(normalized);
        }
    }

    let mut summary = MigrateSummary {
        discovered: keys.len(),
        ..Default::default()
    };

    for key in &keys {
        if !opts.overwrite
            && target
                .exists(key)
                .await
                .map_err(|e| anyhow::anyhow!("检查目标存储对象失败 ({key}): {e}"))?
        {
            summary.skipped += 1;
            continue;
        }

        let Some(bytes) = source
            .read(key)
            .await
            .map_err(|e| anyhow::anyhow!("读取源存储对象失败 ({key}): {e}"))?
        else {
            summary.missing += 1;
            continue;
        };

        if !opts.dry_run {
            target
                .save(&bytes, key)
                .await
                .map_err(|e| anyhow::anyhow!("写入目标存储对象失败 ({key}): {e}"))?;
            let verified = target
                .exists(key)
                .await
                .map_err(|e| anyhow::anyhow!("校验目标存储对象失败 ({key}): {e}"))?;
            ensure!(verified, "写入后未能验证目标对象存在: {key}");

            if opts.delete_source {
                source
                    .delete(key)
                    .await
                    .map_err(|e| anyhow::anyhow!("清理源存储对象失败 ({key}): {e}"))?;
                summary.deleted_source += 1;
            }
        }

        summary.migrated += 1;
    }

    if !opts.dry_run {
        for (id, storage_path, current_url) in &db_rows {
            let normalized = storage_path.trim_start_matches('/').replace('\\', "/");
            let new_url = target.get_public_url(&normalized);
            if new_url != *current_url {
                sqlx::query(
                    "UPDATE media SET public_url = ?, updated_at = datetime('now') WHERE id = ?",
                )
                .bind(&new_url)
                .bind(id)
                .execute(pool)
                .await
                .context("更新 media.public_url 失败")?;
                summary.urls_updated += 1;
            }
        }
    }

    Ok(summary)
}

fn resolve_path(path: &Path) -> Result<PathBuf> {
    if path.is_absolute() {
        Ok(path.to_path_buf())
    } else {
        Ok(std::env::current_dir()?.join(path))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use colophon_core::infra::storage::local::LocalFsStorage;
    use colophon_core::infra::storage::sqlite::SqliteBlobStorage;

    async fn setup_db_with_user_and_media(storage_path: &str, public_url: &str) -> SqlitePool {
        let pool = SqlitePool::connect("sqlite::memory:").await.unwrap();
        colophon_core::db::run_migrations(&pool).await.unwrap();

        sqlx::query(
            "INSERT INTO users (id, username, email, password_hash, display_name, role, created_at)
             VALUES ('u1', 'tester', 't@example.com', 'hash', 'Tester', 'admin', datetime('now'))",
        )
        .execute(&pool)
        .await
        .unwrap();

        sqlx::query(
            "INSERT INTO media (id, uploader_id, kind, mime_type, original_name, stored_name, storage_path, public_url, size_bytes, created_at)
             VALUES ('m1', 'u1', 'image', 'image/png', 'photo.png', 'photo.png', ?, ?, 5, datetime('now'))",
        )
        .bind(storage_path)
        .bind(public_url)
        .execute(&pool)
        .await
        .unwrap();

        pool
    }

    #[tokio::test]
    async fn migrate_local_to_sqlite_and_back_round_trip() {
        let dir = tempfile::tempdir().unwrap();
        let pool =
            setup_db_with_user_and_media("media/photo.png", "/uploads/media/photo.png").await;

        let local = LocalFsStorage::new(dir.path().to_path_buf(), "/uploads".into());
        let sqlite = SqliteBlobStorage::new(pool.clone(), "/uploads".into());

        local.save(b"png-bytes", "media/photo.png").await.unwrap();
        local
            .save(b"webp-bytes", "media/photo.png.webp")
            .await
            .unwrap();

        // Dry run must not write into target.
        let dry = migrate_between_backends(
            &pool,
            &local,
            &sqlite,
            MigrateOptions {
                dry_run: true,
                overwrite: false,
                delete_source: true,
            },
        )
        .await
        .unwrap();
        assert_eq!(dry.discovered, 2);
        assert_eq!(dry.migrated, 2);
        assert_eq!(dry.deleted_source, 0);
        assert!(!sqlite.exists("media/photo.png").await.unwrap());

        // Real migration local -> sqlite with delete_source = true.
        let to_sqlite = migrate_between_backends(
            &pool,
            &local,
            &sqlite,
            MigrateOptions {
                dry_run: false,
                overwrite: false,
                delete_source: true,
            },
        )
        .await
        .unwrap();
        assert_eq!(to_sqlite.migrated, 2);
        assert_eq!(to_sqlite.deleted_source, 2);
        assert_eq!(
            sqlite.read("media/photo.png").await.unwrap(),
            Some(b"png-bytes".to_vec())
        );
        assert_eq!(
            sqlite.read("media/photo.png.webp").await.unwrap(),
            Some(b"webp-bytes".to_vec())
        );
        assert!(!local.exists("media/photo.png").await.unwrap());

        // Migrate back sqlite -> local and verify public_url update when target uses CDN prefix.
        let cdn_local = LocalFsStorage::new(
            dir.path().to_path_buf(),
            "https://cdn.example.com/media".into(),
        );
        let back = migrate_between_backends(
            &pool,
            &sqlite,
            &cdn_local,
            MigrateOptions {
                dry_run: false,
                overwrite: false,
                delete_source: false,
            },
        )
        .await
        .unwrap();
        assert_eq!(back.migrated, 2);
        assert_eq!(back.urls_updated, 1);

        let updated_url: String =
            sqlx::query_scalar("SELECT public_url FROM media WHERE id = 'm1'")
                .fetch_one(&pool)
                .await
                .unwrap();
        assert_eq!(updated_url, "https://cdn.example.com/media/media/photo.png");
    }
}
