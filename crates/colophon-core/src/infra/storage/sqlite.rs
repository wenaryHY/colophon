use std::future::Future;
use std::pin::Pin;

use sqlx::SqlitePool;

use super::traits::{StorageBackend, validate_storage_key};
use crate::shared::error::AppError;

#[derive(Clone)]
pub struct SqliteBlobStorage {
    pool: SqlitePool,
    base_url: String,
}

impl SqliteBlobStorage {
    #[must_use]
    pub fn new(pool: SqlitePool, base_url: String) -> Self {
        Self { pool, base_url }
    }
}

impl StorageBackend for SqliteBlobStorage {
    fn save<'a>(
        &'a self,
        file_data: &'a [u8],
        path: &'a str,
    ) -> Pin<Box<dyn Future<Output = Result<String, AppError>> + Send + 'a>> {
        Box::pin(async move {
            let key = validate_storage_key(path)?;
            let content_type = mime_guess::from_path(&key)
                .first_or_octet_stream()
                .essence_str()
                .to_string();
            let size_bytes = i64::try_from(file_data.len())
                .map_err(|_| AppError::BadRequest("file too large for sqlite blob".into()))?;

            sqlx::query(
                "INSERT INTO media_blobs (storage_path, data, content_type, size_bytes, created_at, updated_at)
                 VALUES (?, ?, ?, ?, datetime('now'), datetime('now'))
                 ON CONFLICT(storage_path) DO UPDATE SET
                     data = excluded.data,
                     content_type = excluded.content_type,
                     size_bytes = excluded.size_bytes,
                     updated_at = datetime('now')",
            )
            .bind(&key)
            .bind(file_data)
            .bind(&content_type)
            .bind(size_bytes)
            .execute(&self.pool)
            .await?;

            Ok(key)
        })
    }

    fn read<'a>(
        &'a self,
        path: &'a str,
    ) -> Pin<Box<dyn Future<Output = Result<Option<Vec<u8>>, AppError>> + Send + 'a>> {
        Box::pin(async move {
            let key = validate_storage_key(path)?;
            let row = sqlx::query_scalar::<_, Vec<u8>>(
                "SELECT data FROM media_blobs WHERE storage_path = ?",
            )
            .bind(&key)
            .fetch_optional(&self.pool)
            .await?;
            Ok(row)
        })
    }

    fn delete<'a>(
        &'a self,
        path: &'a str,
    ) -> Pin<Box<dyn Future<Output = Result<(), AppError>> + Send + 'a>> {
        Box::pin(async move {
            let key = validate_storage_key(path)?;
            sqlx::query("DELETE FROM media_blobs WHERE storage_path = ?")
                .bind(&key)
                .execute(&self.pool)
                .await?;
            Ok(())
        })
    }

    fn exists<'a>(
        &'a self,
        path: &'a str,
    ) -> Pin<Box<dyn Future<Output = Result<bool, AppError>> + Send + 'a>> {
        Box::pin(async move {
            let key = validate_storage_key(path)?;
            let found = sqlx::query_scalar::<_, i64>(
                "SELECT 1 FROM media_blobs WHERE storage_path = ? LIMIT 1",
            )
            .bind(&key)
            .fetch_optional(&self.pool)
            .await?;
            Ok(found.is_some())
        })
    }

    fn list_keys<'a>(
        &'a self,
        prefix: &'a str,
    ) -> Pin<Box<dyn Future<Output = Result<Vec<String>, AppError>> + Send + 'a>> {
        Box::pin(async move {
            let trimmed = prefix.trim_matches('/').replace('\\', "/");
            if trimmed.contains("..") {
                return Err(AppError::Forbidden);
            }

            let keys = if trimmed.is_empty() {
                sqlx::query_scalar::<_, String>(
                    "SELECT storage_path FROM media_blobs ORDER BY storage_path ASC",
                )
                .fetch_all(&self.pool)
                .await?
            } else {
                let prefix_like = format!("{trimmed}/%");
                sqlx::query_scalar::<_, String>(
                    "SELECT storage_path FROM media_blobs
                     WHERE storage_path = ? OR storage_path LIKE ?
                     ORDER BY storage_path ASC",
                )
                .bind(&trimmed)
                .bind(&prefix_like)
                .fetch_all(&self.pool)
                .await?
            };

            Ok(keys)
        })
    }

    fn get_public_url(&self, path: &str) -> String {
        format!(
            "{}/{}",
            self.base_url.trim_end_matches('/'),
            path.trim_start_matches('/')
        )
    }

    fn driver_name(&self) -> &'static str {
        "sqlite"
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use sqlx::sqlite::{SqliteConnectOptions, SqliteJournalMode, SqlitePoolOptions};
    use std::str::FromStr;

    async fn setup_db(url: &str) -> SqlitePool {
        let opts = SqliteConnectOptions::from_str(url)
            .unwrap()
            .journal_mode(SqliteJournalMode::Wal);
        let pool = SqlitePoolOptions::new()
            .max_connections(2)
            .connect_with(opts)
            .await
            .unwrap();
        crate::db::run_migrations(&pool).await.unwrap();
        pool
    }

    #[tokio::test]
    async fn sqlite_blob_crud_and_traversal_protection() {
        let pool = setup_db("sqlite::memory:").await;
        let storage = SqliteBlobStorage::new(pool, "/uploads".into());
        assert_eq!(storage.driver_name(), "sqlite");

        assert!(storage.save(b"bad", "../escape.png").await.is_err());
        assert!(storage.read("/abs.png").await.is_err());

        storage.save(b"bytes-1", "media/test.png").await.unwrap();
        storage
            .save(b"bytes-2", "media/test.png.webp")
            .await
            .unwrap();
        assert!(storage.exists("media/test.png").await.unwrap());
        assert_eq!(
            storage.read("media/test.png").await.unwrap(),
            Some(b"bytes-1".to_vec())
        );
        assert_eq!(storage.read("media/missing.png").await.unwrap(), None);

        let keys = storage.list_keys("media").await.unwrap();
        assert_eq!(keys, vec!["media/test.png", "media/test.png.webp"]);

        storage.delete("media/test.png").await.unwrap();
        assert!(!storage.exists("media/test.png").await.unwrap());
    }

    #[tokio::test]
    async fn sqlite_blob_survives_single_file_vacuum_into_backup() {
        let dir = tempfile::tempdir().unwrap();
        let src_db = dir.path().join("live.db");
        let backup_db = dir.path().join("snapshot.db");

        let src_url = format!(
            "sqlite://{}?mode=rwc",
            src_db.to_string_lossy().replace('\\', "/")
        );
        let pool = setup_db(&src_url).await;
        let storage = SqliteBlobStorage::new(pool.clone(), "/uploads".into());

        let payload = b"single-file-sqlite-wal-blob-payload".to_vec();
        storage.save(&payload, "media/hero.png").await.unwrap();

        // Take consistent single-file snapshot while DB is live in WAL mode.
        let sql = format!(
            "VACUUM INTO '{}'",
            backup_db
                .to_string_lossy()
                .replace('\\', "/")
                .replace('\'', "''")
        );
        sqlx::query(sqlx::AssertSqlSafe(sql))
            .execute(&pool)
            .await
            .unwrap();
        drop(storage);
        pool.close().await;

        // Remove original live DB + WAL/SHM to prove snapshot.db alone contains the media blob.
        let _ = std::fs::remove_file(&src_db);
        let _ = std::fs::remove_file(dir.path().join("live.db-wal"));
        let _ = std::fs::remove_file(dir.path().join("live.db-shm"));

        let backup_url = format!(
            "sqlite://{}?mode=ro",
            backup_db.to_string_lossy().replace('\\', "/")
        );
        let backup_pool = SqlitePool::connect(&backup_url).await.unwrap();
        let restored = SqliteBlobStorage::new(backup_pool.clone(), "/uploads".into());
        assert_eq!(
            restored.read("media/hero.png").await.unwrap(),
            Some(payload)
        );
        backup_pool.close().await;
    }
}
