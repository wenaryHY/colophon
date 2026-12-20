use std::future::Future;
use std::path::PathBuf;
use std::pin::Pin;
use tokio::fs;
use tokio::io::{AsyncReadExt, AsyncSeekExt};
use tokio_util::io::ReaderStream;
use walkdir::WalkDir;

use super::traits::{StorageBackend, StorageFuture, StreamSource, validate_storage_key};
use crate::shared::error::AppError;

pub struct LocalFsStorage {
    pub base_dir: PathBuf,
    pub base_url: String,
}

/// Backward-compatible alias for `LocalFsStorage`.
pub type LocalStorage = LocalFsStorage;

impl LocalFsStorage {
    #[must_use]
    pub fn new(base_dir: PathBuf, base_url: String) -> Self {
        Self { base_dir, base_url }
    }

    /// H-3: 路径遍历防护 — 校验最终路径在 `base_dir` 内
    fn validate_path(&self, path: &str) -> Result<(String, PathBuf), AppError> {
        let key = validate_storage_key(path)?;
        let full_path = self.base_dir.join(&key);

        let mut depth: i32 = 0;
        for component in std::path::Path::new(&key).components() {
            match component {
                std::path::Component::Normal(_) => depth += 1,
                std::path::Component::ParentDir => depth -= 1,
                _ => {}
            }
            if depth < 0 {
                return Err(AppError::Forbidden);
            }
        }

        Ok((key, full_path))
    }
}

impl StorageBackend for LocalFsStorage {
    fn save<'a>(
        &'a self,
        file_data: &'a [u8],
        path: &'a str,
    ) -> Pin<Box<dyn Future<Output = Result<String, AppError>> + Send + 'a>> {
        Box::pin(async move {
            let (key, full_path) = self.validate_path(path)?;
            if let Some(parent) = full_path.parent() {
                fs::create_dir_all(parent).await?;
            }
            fs::write(&full_path, file_data).await?;
            Ok(key)
        })
    }

    fn read<'a>(
        &'a self,
        path: &'a str,
    ) -> Pin<Box<dyn Future<Output = Result<Option<Vec<u8>>, AppError>> + Send + 'a>> {
        Box::pin(async move {
            let (_key, full_path) = self.validate_path(path)?;
            match fs::read(&full_path).await {
                Ok(bytes) => Ok(Some(bytes)),
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
                Err(e) => Err(AppError::Io(e)),
            }
        })
    }

    fn open_stream<'a>(&'a self, path: &'a str) -> StorageFuture<'a, Option<StreamSource>> {
        Box::pin(async move {
            let (_, full_path) = self.validate_path(path)?;
            let mut file = match fs::File::open(full_path).await {
                Ok(file) => file,
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
                Err(e) => return Err(e.into()),
            };
            let meta = file.metadata().await?;
            if !meta.is_file() {
                return Ok(None);
            }
            Ok(Some(StreamSource::new(
                meta.len(),
                move |range| async move {
                    file.seek(std::io::SeekFrom::Start(range.start)).await?;
                    Ok(ReaderStream::with_capacity(
                        file.take(range.end - range.start),
                        64 * 1024,
                    ))
                },
            )))
        })
    }

    fn delete<'a>(
        &'a self,
        path: &'a str,
    ) -> Pin<Box<dyn Future<Output = Result<(), AppError>> + Send + 'a>> {
        Box::pin(async move {
            let (_key, full_path) = self.validate_path(path)?;
            match fs::remove_file(full_path).await {
                Ok(()) => Ok(()),
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
                Err(e) => Err(AppError::Io(e)),
            }
        })
    }

    fn exists<'a>(
        &'a self,
        path: &'a str,
    ) -> Pin<Box<dyn Future<Output = Result<bool, AppError>> + Send + 'a>> {
        Box::pin(async move {
            let (_key, full_path) = self.validate_path(path)?;
            Ok(fs::try_exists(&full_path).await?)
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

            let base_dir = self.base_dir.clone();
            let scan_dir = if trimmed.is_empty() {
                base_dir.clone()
            } else {
                base_dir.join(&trimmed)
            };

            let keys = tokio::task::spawn_blocking(move || -> Result<Vec<String>, AppError> {
                if !scan_dir.exists() {
                    return Ok(Vec::new());
                }
                let mut found = Vec::new();
                for entry in WalkDir::new(&scan_dir)
                    .into_iter()
                    .filter_map(std::result::Result::ok)
                {
                    if !entry.file_type().is_file() {
                        continue;
                    }
                    if let Ok(rel) = entry.path().strip_prefix(&base_dir) {
                        let key = rel.to_string_lossy().replace('\\', "/");
                        if key != ".gitkeep" && !key.is_empty() {
                            found.push(key);
                        }
                    }
                }
                found.sort();
                Ok(found)
            })
            .await
            .map_err(|e| AppError::Internal(format!("list_keys join error: {e}")))??;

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
        "local"
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::TempDir;

    /// H-3: 路径遍历攻击测试 — 尝试写入 ../../../tmp/evil.txt
    #[tokio::test]
    async fn security_fix_h3_rejects_path_traversal_with_dot_dot() {
        let tmp = TempDir::new().unwrap();
        let storage = LocalFsStorage::new(tmp.path().to_path_buf(), "/uploads".into());
        let result = storage.save(b"evil", "../../../tmp/evil.txt").await;
        assert!(
            result.is_err(),
            "path traversal with ../ should be rejected"
        );
    }

    /// H-3: 路径遍历攻击测试 — 尝试写入绝对路径 /etc/cron.d/evil
    #[tokio::test]
    async fn security_fix_h3_rejects_absolute_path_outside_base() {
        let tmp = TempDir::new().unwrap();
        let storage = LocalFsStorage::new(tmp.path().to_path_buf(), "/uploads".into());
        let result = storage.save(b"evil", "/etc/cron.d/evil").await;
        assert!(
            result.is_err(),
            "path traversal with leading / should be rejected"
        );
    }

    #[tokio::test]
    async fn local_fs_save_read_list_delete_round_trip() {
        let tmp = TempDir::new().unwrap();
        let storage = LocalFsStorage::new(tmp.path().to_path_buf(), "/uploads".into());
        assert_eq!(storage.driver_name(), "local");

        storage.save(b"hello-png", "media/a.png").await.unwrap();
        storage
            .save(b"hello-webp", "media/a.png.webp")
            .await
            .unwrap();
        assert!(storage.exists("media/a.png").await.unwrap());
        assert_eq!(
            storage.read("media/a.png").await.unwrap(),
            Some(b"hello-png".to_vec())
        );
        assert_eq!(storage.read("media/missing.png").await.unwrap(), None);

        let keys = storage.list_keys("media").await.unwrap();
        assert_eq!(keys, vec!["media/a.png", "media/a.png.webp"]);

        storage.delete("media/a.png").await.unwrap();
        assert!(!storage.exists("media/a.png").await.unwrap());
    }
}
