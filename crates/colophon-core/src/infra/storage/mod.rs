pub mod local;
pub mod s3;
pub mod sqlite;
pub mod traits;

use std::path::PathBuf;
use std::sync::Arc;

use sqlx::SqlitePool;

use crate::config::{StorageConfig, StorageDriver};
use crate::shared::error::AppError;

use self::local::LocalFsStorage;
use self::sqlite::SqliteBlobStorage;
use self::traits::StorageBackend;

/// 根据 `[storage]` 配置构建对应的媒体存储后端。
pub async fn build_storage_backend(
    config: &StorageConfig,
    pool: SqlitePool,
    upload_dir: PathBuf,
) -> Result<Arc<dyn StorageBackend>, AppError> {
    build_storage_backend_for_driver(config.driver, config, pool, upload_dir).await
}

/// 根据显式指定的驱动类型构建媒体存储后端（供服务端启动与 `migrate-media` CLI 复用）。
pub async fn build_storage_backend_for_driver(
    driver: StorageDriver,
    config: &StorageConfig,
    pool: SqlitePool,
    upload_dir: PathBuf,
) -> Result<Arc<dyn StorageBackend>, AppError> {
    match driver {
        StorageDriver::Sqlite => Ok(Arc::new(SqliteBlobStorage::new(
            pool,
            "/uploads".to_string(),
        ))),
        StorageDriver::Local => Ok(Arc::new(LocalFsStorage::new(
            upload_dir,
            "/uploads".to_string(),
        ))),
        StorageDriver::S3 => s3::build_s3_storage(&config.s3).await,
    }
}
