use bytes::Bytes;
use futures_util::stream::BoxStream;
use std::future::Future;
use std::ops::Range;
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

type ByteStream = BoxStream<'static, std::io::Result<Bytes>>;
type ReadRange = Box<dyn FnOnce(Range<u64>) -> StorageFuture<'static, ByteStream> + Send>;

/// Metadata first. Open at most one half-open byte range after HTTP validation.
pub struct StreamSource {
    pub size: u64,
    read: ReadRange,
}

impl StreamSource {
    pub fn new<F, Fut, S>(size: u64, read: F) -> Self
    where
        F: FnOnce(Range<u64>) -> Fut + Send + 'static,
        Fut: Future<Output = Result<S, AppError>> + Send + 'static,
        S: futures_util::Stream<Item = std::io::Result<Bytes>> + Send + 'static,
    {
        Self {
            size,
            read: Box::new(move |range| {
                Box::pin(async move { Ok(Box::pin(read(range).await?) as ByteStream) })
            }),
        }
    }

    pub async fn stream(self, range: Range<u64>) -> Result<ByteStream, AppError> {
        if range.start > range.end || range.end > self.size {
            return Err(AppError::BadRequest("Invalid byte range".into()));
        }
        if range.is_empty() {
            return Ok(Box::pin(futures_util::stream::empty()));
        }
        (self.read)(range).await
    }
}

pub trait StorageBackend: Send + Sync {
    fn save<'a>(&'a self, file_data: &'a [u8], path: &'a str) -> StorageFuture<'a, String>;

    fn read<'a>(&'a self, path: &'a str) -> StorageFuture<'a, Option<Vec<u8>>>;

    fn open_stream<'a>(&'a self, path: &'a str) -> StorageFuture<'a, Option<StreamSource>> {
        Box::pin(async move {
            Ok(self.read(path).await?.map(|data| {
                StreamSource::new(data.len() as u64, move |range| async move {
                    let start = usize::try_from(range.start).unwrap();
                    let end = usize::try_from(range.end).unwrap();
                    Ok(futures_util::stream::once(async move {
                        Ok(Bytes::from(data).slice(start..end))
                    }))
                })
            }))
        })
    }

    fn delete<'a>(&'a self, path: &'a str) -> StorageFuture<'a, ()>;

    fn exists<'a>(&'a self, path: &'a str) -> StorageFuture<'a, bool>;

    fn list_keys<'a>(&'a self, prefix: &'a str) -> StorageFuture<'a, Vec<String>>;

    fn get_public_url(&self, path: &str) -> String;

    fn driver_name(&self) -> &'static str;
}
