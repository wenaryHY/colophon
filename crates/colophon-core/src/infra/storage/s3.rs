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
    use crate::infra::storage::traits::validate_storage_key;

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
