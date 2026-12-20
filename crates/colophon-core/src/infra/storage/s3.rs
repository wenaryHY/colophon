use std::sync::Arc;

use crate::config::S3StorageConfig;
use crate::shared::error::AppError;

use super::traits::StorageBackend;

#[cfg(feature = "s3")]
mod impl_s3 {
    use std::future::Future;
    use std::pin::Pin;

    use aws_sdk_s3::Client;
    use aws_sdk_s3::config::{Credentials, Region};
    use aws_sdk_s3::error::SdkError;
    use aws_sdk_s3::operation::get_object::GetObjectError;
    use aws_sdk_s3::operation::head_object::HeadObjectError;
    use aws_sdk_s3::primitives::ByteStream;

    use super::{AppError, S3StorageConfig, StorageBackend};
    use crate::infra::storage::traits::{StorageFuture, StreamSource, validate_storage_key};

    fn needs_isolation(key: &str) -> bool {
        let ext = key.rsplit_once('.').map_or("", |(_, ext)| ext);
        ext == "svg" || crate::modules::media::service::inline_mime(ext).is_none()
    }

    #[derive(Clone)]
    pub struct S3Storage {
        client: Client,
        bucket: String,
        prefix: String,
        public_url: Option<String>,
    }

    impl S3Storage {
        #[must_use]
        pub fn new(client: Client, bucket: String, prefix: &str, public_url: Option<&str>) -> Self {
            Self {
                client,
                bucket,
                prefix: prefix.trim_matches('/').to_string(),
                public_url: public_url
                    .map(|u| u.trim_end_matches('/').to_string())
                    .filter(|u| !u.is_empty()),
            }
        }

        pub async fn from_config(cfg: &S3StorageConfig) -> Result<Self, AppError> {
            if cfg.bucket.trim().is_empty() {
                return Err(AppError::Internal(
                    "S3 媒体存储已启用但未配置 storage.s3.bucket".into(),
                ));
            }

            let region = if cfg.region.trim().is_empty() {
                "us-east-1".to_string()
            } else {
                cfg.region.trim().to_string()
            };

            let shared = aws_config::defaults(aws_config::BehaviorVersion::latest())
                .region(Region::new(region.clone()))
                .load()
                .await;
            let mut builder = aws_sdk_s3::config::Builder::from(&shared)
                .region(Region::new(region))
                .force_path_style(cfg.force_path_style);

            if !cfg.endpoint.trim().is_empty() {
                builder = builder.endpoint_url(cfg.endpoint.trim());
            }
            if !cfg.access_key_id.trim().is_empty() && !cfg.secret_access_key.trim().is_empty() {
                let creds = Credentials::new(
                    cfg.access_key_id.trim(),
                    cfg.secret_access_key.trim(),
                    None,
                    None,
                    "colophon-config",
                );
                builder = builder.credentials_provider(creds);
            }

            let client = Client::from_conf(builder.build());
            Ok(Self::new(
                client,
                cfg.bucket.trim().to_string(),
                &cfg.prefix,
                Some(cfg.public_url.as_str()),
            ))
        }

        fn object_key(&self, key: &str) -> String {
            if self.prefix.is_empty() {
                key.to_string()
            } else {
                format!("{}/{}", self.prefix, key)
            }
        }

        fn strip_prefix<'a>(&self, full_key: &'a str) -> Option<&'a str> {
            if self.prefix.is_empty() {
                Some(full_key)
            } else {
                full_key
                    .strip_prefix(&format!("{}/", self.prefix))
                    .or_else(|| full_key.strip_prefix(&self.prefix))
            }
        }
    }

    impl StorageBackend for S3Storage {
        fn save<'a>(
            &'a self,
            file_data: &'a [u8],
            path: &'a str,
        ) -> Pin<Box<dyn Future<Output = Result<String, AppError>> + Send + 'a>> {
            Box::pin(async move {
                let key = validate_storage_key(path)?;
                let object_key = self.object_key(&key);
                let content_type = mime_guess::from_path(&key)
                    .first_or_octet_stream()
                    .essence_str()
                    .to_string();

                let isolated = needs_isolation(&key);
                self.client
                    .put_object()
                    .bucket(&self.bucket)
                    .key(&object_key)
                    .content_type(if isolated {
                        "application/octet-stream".to_owned()
                    } else {
                        content_type
                    })
                    .set_content_disposition(isolated.then(|| "attachment".to_owned()))
                    .body(ByteStream::from(file_data.to_vec()))
                    .send()
                    .await
                    .map_err(|e| AppError::Anyhow(anyhow::anyhow!("S3 upload failed: {e}")))?;
                Ok(key)
            })
        }

        fn read<'a>(
            &'a self,
            path: &'a str,
        ) -> Pin<Box<dyn Future<Output = Result<Option<Vec<u8>>, AppError>> + Send + 'a>> {
            Box::pin(async move {
                let key = validate_storage_key(path)?;
                let object_key = self.object_key(&key);
                match self
                    .client
                    .get_object()
                    .bucket(&self.bucket)
                    .key(&object_key)
                    .send()
                    .await
                {
                    Ok(output) => {
                        let data = output.body.collect().await.map_err(|e| {
                            AppError::Anyhow(anyhow::anyhow!("S3 body collect failed: {e}"))
                        })?;
                        Ok(Some(data.into_bytes().to_vec()))
                    }
                    Err(SdkError::ServiceError(err))
                        if matches!(err.err(), GetObjectError::NoSuchKey(_)) =>
                    {
                        Ok(None)
                    }
                    Err(e) => Err(AppError::Anyhow(anyhow::anyhow!("S3 get failed: {e}"))),
                }
            })
        }

        fn open_stream<'a>(&'a self, path: &'a str) -> StorageFuture<'a, Option<StreamSource>> {
            Box::pin(async move {
                let key = self.object_key(&validate_storage_key(path)?);
                let metadata = match self
                    .client
                    .head_object()
                    .bucket(&self.bucket)
                    .key(&key)
                    .send()
                    .await
                {
                    Ok(meta) => meta,
                    Err(SdkError::ServiceError(err)) if err.err().is_not_found() => {
                        return Ok(None);
                    }
                    Err(e) => return Err(AppError::Anyhow(anyhow::anyhow!("S3 head failed: {e}"))),
                };
                let size = metadata
                    .content_length()
                    .and_then(|n| u64::try_from(n).ok())
                    .ok_or_else(|| AppError::Internal("Missing S3 object size".into()))?;
                let get = self
                    .client
                    .get_object()
                    .bucket(&self.bucket)
                    .key(key)
                    .set_if_match(metadata.e_tag().map(str::to_owned));
                Ok(Some(StreamSource::new(size, move |span| async move {
                    let len = span.end - span.start;
                    let partial = len != size;
                    let range = format!("{}-{}", span.start, span.end - 1);
                    let request = if partial {
                        get.range(format!("bytes={range}"))
                    } else {
                        get
                    };
                    let object = request
                        .send()
                        .await
                        .map_err(|e| AppError::Anyhow(anyhow::anyhow!("S3 get failed: {e}")))?;
                    // Never send the beginning of a complete object as a seeked response.
                    if object.content_length().and_then(|n| u64::try_from(n).ok()) != Some(len)
                        || (partial
                            && object.content_range()
                                != Some(format!("bytes {range}/{size}").as_str()))
                    {
                        return Err(AppError::Internal("Unexpected S3 byte range".into()));
                    }
                    Ok(tokio_util::io::ReaderStream::with_capacity(
                        object.body.into_async_read(),
                        64 * 1024,
                    ))
                })))
            })
        }

        fn delete<'a>(
            &'a self,
            path: &'a str,
        ) -> Pin<Box<dyn Future<Output = Result<(), AppError>> + Send + 'a>> {
            Box::pin(async move {
                let key = validate_storage_key(path)?;
                let object_key = self.object_key(&key);
                self.client
                    .delete_object()
                    .bucket(&self.bucket)
                    .key(&object_key)
                    .send()
                    .await
                    .map_err(|e| AppError::Anyhow(anyhow::anyhow!("S3 delete failed: {e}")))?;
                Ok(())
            })
        }

        fn exists<'a>(
            &'a self,
            path: &'a str,
        ) -> Pin<Box<dyn Future<Output = Result<bool, AppError>> + Send + 'a>> {
            Box::pin(async move {
                let key = validate_storage_key(path)?;
                let object_key = self.object_key(&key);
                match self
                    .client
                    .head_object()
                    .bucket(&self.bucket)
                    .key(&object_key)
                    .send()
                    .await
                {
                    Ok(_) => Ok(true),
                    Err(SdkError::ServiceError(err))
                        if matches!(err.err(), HeadObjectError::NotFound(_)) =>
                    {
                        Ok(false)
                    }
                    Err(e) => Err(AppError::Anyhow(anyhow::anyhow!("S3 head failed: {e}"))),
                }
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

                let list_prefix = if trimmed.is_empty() {
                    if self.prefix.is_empty() {
                        None
                    } else {
                        Some(format!("{}/", self.prefix))
                    }
                } else {
                    Some(self.object_key(&trimmed))
                };

                let mut keys = Vec::new();
                let mut token: Option<String> = None;
                loop {
                    let mut req = self.client.list_objects_v2().bucket(&self.bucket);
                    if let Some(ref p) = list_prefix {
                        req = req.prefix(p);
                    }
                    if let Some(ref t) = token {
                        req = req.continuation_token(t);
                    }
                    let resp = req
                        .send()
                        .await
                        .map_err(|e| AppError::Anyhow(anyhow::anyhow!("S3 list failed: {e}")))?;
                    for obj in resp.contents() {
                        if let Some(full) = obj.key()
                            && let Some(rel) = self.strip_prefix(full)
                        {
                            let cleaned = rel.trim_start_matches('/');
                            if !cleaned.is_empty() {
                                keys.push(cleaned.to_string());
                            }
                        }
                    }
                    if resp.is_truncated() == Some(true) {
                        token = resp.next_continuation_token().map(str::to_string);
                    } else {
                        break;
                    }
                }
                keys.sort();
                Ok(keys)
            })
        }

        fn get_public_url(&self, path: &str) -> String {
            let trimmed = path.trim_start_matches('/');
            if needs_isolation(trimmed) {
                return format!("/uploads/{trimmed}");
            }
            match self.public_url {
                Some(ref base) => format!("{base}/{trimmed}"),
                None => format!("/uploads/{trimmed}"),
            }
        }

        fn driver_name(&self) -> &'static str {
            "s3"
        }
    }
    #[cfg(test)]
    mod tests {
        use super::*;
        use futures_util::TryStreamExt;
        use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};

        fn client(endpoint: &str) -> Client {
            let config = aws_sdk_s3::Config::builder()
                .behavior_version_latest()
                .region(Region::new("us-east-1"))
                .credentials_provider(Credentials::new(
                    "colophon-test",
                    "temporary-test-key",
                    None,
                    None,
                    "fixture",
                ))
                .force_path_style(true)
                .endpoint_url(endpoint)
                .build();
            Client::from_conf(config)
        }

        #[tokio::test]
        async fn s3_stream_requests_only_the_selected_bytes() {
            let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
            let endpoint = format!("http://{}", listener.local_addr().unwrap());
            let server = tokio::spawn(async move {
                for method in ["HEAD", "GET"] {
                    let (socket, _) = listener.accept().await.unwrap();
                    let mut reader = BufReader::new(socket);
                    let mut headers = String::new();
                    while !headers.ends_with("\r\n\r\n") {
                        assert!(reader.read_line(&mut headers).await.unwrap() > 0);
                    }
                    assert!(headers.starts_with(&format!("{method} /media/demo/movie.mp4")));
                    let response = if method == "HEAD" {
                        "HTTP/1.1 200 OK\r\nContent-Length: 90000000\r\nETag: \"abc\"\r\nConnection: close\r\n\r\n"
                    } else {
                        let headers = headers.to_ascii_lowercase();
                        assert!(headers.contains("\r\nrange: bytes=999-1001\r\n"));
                        assert!(headers.contains("\r\nif-match: \"abc\"\r\n"));
                        "HTTP/1.1 206 Partial Content\r\nContent-Length: 3\r\nContent-Range: bytes 999-1001/90000000\r\nConnection: close\r\n\r\nxyz"
                    };
                    reader
                        .get_mut()
                        .write_all(response.as_bytes())
                        .await
                        .unwrap();
                }
            });
            let storage = S3Storage::new(client(&endpoint), "media".into(), "demo", None);
            let object = storage.open_stream("movie.mp4").await.unwrap().unwrap();
            assert_eq!(object.size, 90_000_000);
            let mut stream = object.stream(999..1002).await.unwrap();
            let mut body = Vec::new();
            while let Some(bytes) = stream.try_next().await.unwrap() {
                body.extend_from_slice(&bytes);
            }
            assert_eq!(body, b"xyz");
            server.await.unwrap();
        }

        #[tokio::test]
        #[ignore = "requires a disposable local MinIO server with fixture credentials"]
        async fn s3_stream_minio_roundtrip() {
            let port: u16 = std::env::var("MINIO_TEST_PORT").unwrap().parse().unwrap();
            let client = client(&format!("http://127.0.0.1:{port}"));
            let bucket = format!("video-test-{}", uuid::Uuid::new_v4());
            client.create_bucket().bucket(&bucket).send().await.unwrap();
            let storage = S3Storage::new(client.clone(), bucket.clone(), "tenant", None);
            let data: Vec<_> = (0..=250u8).cycle().take(2_000_000).collect();
            let key = "media/demo.mp4";
            assert!(storage.open_stream(key).await.unwrap().is_none());
            storage.save(&data, key).await.unwrap();
            for range in [0..1, 100_001..310_003, 1_999_984..2_000_000, 0..2_000_000] {
                let source = storage.open_stream(key).await.unwrap().unwrap();
                let mut stream = source.stream(range.clone()).await.unwrap();
                let mut body = Vec::new();
                while let Some(chunk) = stream.try_next().await.unwrap() {
                    assert!(chunk.len() <= 64 * 1024);
                    body.extend_from_slice(&chunk);
                }
                assert_eq!(
                    body,
                    &data[usize::try_from(range.start).unwrap()
                        ..usize::try_from(range.end).unwrap()]
                );
            }
            storage.delete(key).await.unwrap();
            client.delete_bucket().bucket(&bucket).send().await.unwrap();
        }
    }
}

#[cfg(feature = "s3")]
pub use impl_s3::S3Storage;

#[cfg(feature = "s3")]
pub async fn build_s3_storage(cfg: &S3StorageConfig) -> Result<Arc<dyn StorageBackend>, AppError> {
    Ok(Arc::new(S3Storage::from_config(cfg).await?))
}

#[cfg(not(feature = "s3"))]
#[allow(clippy::unused_async)]
pub async fn build_s3_storage(_cfg: &S3StorageConfig) -> Result<Arc<dyn StorageBackend>, AppError> {
    Err(AppError::Internal(
        "S3 存储后端需要开启 Cargo feature `s3` 编译（--features s3）".into(),
    ))
}
