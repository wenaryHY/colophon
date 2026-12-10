use std::future::Future;
use std::pin::Pin;

use crate::shared::error::AppError;

/// 校验并规范化存储相对路径，防止路径遍历或空 key。
pub fn validate_storage_key(path: &str) -> Result<String, AppError> {
    if path.is_empty() || path.starts_with('/') || path.starts_with('\\') || path.contains("..") {
        return Err(AppError::Forbidden);
    }

    let normalized = path.replace('\\', "/");
    let mut parts = Vec::new();
    for segment in normalized.split('/') {
        if segment.is_empty() || segment == "." || segment == ".." {
            return Err(AppError::Forbidden);
        }
        parts.push(segment);
    }

    if parts.is_empty() {
        return Err(AppError::Forbidden);
    }

    Ok(parts.join("/"))
}

pub type StorageFuture<'a, T> = Pin<Box<dyn Future<Output = Result<T, AppError>> + Send + 'a>>;

pub trait StorageBackend: Send + Sync {
    fn save<'a>(&'a self, file_data: &'a [u8], path: &'a str) -> StorageFuture<'a, String>;

    fn read<'a>(&'a self, path: &'a str) -> StorageFuture<'a, Option<Vec<u8>>>;

    fn delete<'a>(&'a self, path: &'a str) -> StorageFuture<'a, ()>;

    fn exists<'a>(&'a self, path: &'a str) -> StorageFuture<'a, bool>;

    fn list_keys<'a>(&'a self, prefix: &'a str) -> StorageFuture<'a, Vec<String>>;

    fn get_public_url(&self, path: &str) -> String;

    fn driver_name(&self) -> &'static str;
}
