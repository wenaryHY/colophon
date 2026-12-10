//! WebP 转换后台工作器。
//!
//! 通过 bounded channel 接收转换任务，在 spawn_blocking 中执行 CPU 密集的图片处理。
//! Semaphore 控制并发数，防止内存叠加。
//!
//! 架构：
//!   mpsc channel → run_conversion_loop → process_one_job
//!     ├─ acquire semaphore permit（限流）
//!     ├─ spawn_blocking（CPU 密集：读文件 → 解码 → 缩放 → 编码）
//!     ├─ atomic write（异步 IO）
//!     └─ DB update（异步）
//!
//! 关闭时：CancellationToken 触发 → 排空队列中已投递的任务 → 退出

use std::sync::Arc;
use std::time::Duration;

use sqlx::SqlitePool;
use tokio::sync::{Semaphore, mpsc};
use tokio_util::sync::CancellationToken;
use tracing;

use super::converter;
use super::repository;
use crate::bootstrap::config::MediaConfig;
use crate::infra::storage::traits::StorageBackend;

/// 转换任务
#[derive(Debug, Clone)]
pub struct ConversionJob {
    pub media_id: String,
    pub storage_path: String,
    pub mime_type: String,
    pub file_size: u64,
}

/// 启动 WebP 转换 worker，返回 sender 和 JoinHandle。
///
/// sender 用于投递任务（存入 `AppState.converter_send`）。
/// handle 用于关闭时等待排空。
pub fn start_webp_worker(
    pool: SqlitePool,
    storage: Arc<dyn StorageBackend>,
    config: &MediaConfig,
    shutdown_token: CancellationToken,
) -> (mpsc::Sender<ConversionJob>, tokio::task::JoinHandle<()>) {
    let max_concurrent = config.webp_max_concurrent.max(1);
    let channel_cap = max_concurrent * 20;
    let (tx, rx) = mpsc::channel::<ConversionJob>(channel_cap);
    let semaphore = Arc::new(Semaphore::new(max_concurrent));
    let max_edge = config.webp_max_edge;
    let quality = config.webp_quality as f32;

    let handle = tokio::spawn(run_conversion_loop(
        rx,
        semaphore,
        pool,
        storage,
        max_edge,
        quality,
        shutdown_token,
    ));

    (tx, handle)
}

async fn run_conversion_loop(
    mut rx: mpsc::Receiver<ConversionJob>,
    semaphore: Arc<Semaphore>,
    pool: SqlitePool,
    storage: Arc<dyn StorageBackend>,
    max_edge: u32,
    quality: f32,
    shutdown_token: CancellationToken,
) {
    loop {
        tokio::select! {
            _ = shutdown_token.cancelled() => {
                tracing::info!(
                    module = "webp_worker",
                    "shutdown signal received, draining queue"
                );
                // 排空队列中已投递的任务
                while let Ok(job) = rx.try_recv() {
                    process_one_job(
                        &semaphore, &pool, &storage, job, max_edge, quality
                    ).await;
                }
                tracing::info!(module = "webp_worker", "shutdown complete");
                break;
            }
            job = rx.recv() => {
                let Some(job) = job else { break; }; // channel closed
                process_one_job(
                    &semaphore, &pool, &storage, job, max_edge, quality
                ).await;
            }
            _ = tokio::time::sleep(Duration::from_secs(300)) => {
                // 每 5 分钟重新扫描 pending 记录（补偿可能因 channel 满而丢失的消息）
                if let Ok(pending) = repository::list_pending_conversions(&pool).await {
                    for item in pending {
                        let job = ConversionJob {
                            media_id: item.id,
                            storage_path: item.storage_path,
                            mime_type: item.mime_type.clone(),
                            file_size: item.size_bytes as u64,
                        };
                        process_one_job(&semaphore, &pool, &storage, job, max_edge, quality).await;
                    }
                }
            }
        }
    }
}

async fn process_one_job(
    semaphore: &Semaphore,
    pool: &SqlitePool,
    storage: &Arc<dyn StorageBackend>,
    job: ConversionJob,
    max_edge: u32,
    quality: f32,
) {
    // 获取信号量——阻塞直到有空余并发槽位
    let Ok(_permit) = semaphore.acquire().await else {
        tracing::warn!(media_id = %job.media_id, "webp semaphore closed, skipping job");
        return;
    };

    // 防御性检查：如果上游遗漏了跳过条件，此处兜底并清除 pending
    if converter::should_skip_conversion(&job.mime_type, job.file_size) {
        let _ = sqlx::query(
            "UPDATE media SET conversion_status = '', conversion_retries = 0, conversion_error = NULL WHERE id = ?"
        )
        .bind(&job.media_id)
        .execute(pool)
        .await;
        tracing::debug!(media_id = %job.media_id, mime = %job.mime_type, "skipped conversion (defensive check)");
        return;
    }

    // Step 1: 从存储后端读取原始字节，并在 spawn_blocking 执行 CPU 密集编码
    let input = match storage.read(&job.storage_path).await {
        Ok(Some(bytes)) => bytes,
        Ok(None) => {
            let _ = sqlx::query(
                "UPDATE media SET conversion_status = 'failed', conversion_retries = conversion_retries + 1, \
                 conversion_error = ?, updated_at = datetime('now') WHERE id = ?",
            )
            .bind("source media object not found")
            .bind(&job.media_id)
            .execute(pool)
            .await;
            tracing::warn!(module = "webp_worker", media_id = %job.media_id, path = %job.storage_path, "source media object missing");
            return;
        }
        Err(e) => {
            let _ = sqlx::query(
                "UPDATE media SET conversion_status = 'failed', conversion_retries = conversion_retries + 1, \
                 conversion_error = ?, updated_at = datetime('now') WHERE id = ?",
            )
            .bind(format!("读取原图失败: {e}"))
            .bind(&job.media_id)
            .execute(pool)
            .await;
            tracing::warn!(module = "webp_worker", media_id = %job.media_id, error = %e, "failed to read source media");
            return;
        }
    };

    let cpu_result = tokio::task::spawn_blocking(move || -> Result<Vec<u8>, anyhow::Error> {
        converter::convert_to_webp(&input, max_edge, quality).map_err(|e| anyhow::anyhow!("{}", e))
    })
    .await;

    let webp_data = match cpu_result {
        Ok(Ok(data)) => data,
        Ok(Err(e)) => {
            // 转换失败：更新 DB 状态
            let _ = sqlx::query(
                "UPDATE media SET conversion_status = 'failed', conversion_retries = conversion_retries + 1, \
                 conversion_error = ?, updated_at = datetime('now') WHERE id = ?"
            )
            .bind(format!("{}", e))
            .bind(&job.media_id)
            .execute(pool)
            .await;
            tracing::warn!(
                module = "webp_worker",
                media_id = %job.media_id,
                error = %e,
                "conversion failed"
            );
            return;
        }
        Err(join_err) => {
            tracing::error!(
                module = "webp_worker",
                media_id = %job.media_id,
                error = %join_err,
                "spawn_blocking panicked"
            );
            return;
        }
    };

    let webp_len = webp_data.len();

    // Step 2: 保存 WebP 衍生版本到同一存储后端（原文件保持 untouched）
    let webp_storage_path = format!("{}.webp", job.storage_path);
    match storage.save(&webp_data, &webp_storage_path).await {
        Ok(_) => {
            // WebP 文件已独立保存，原文件 untouched
        }
        Err(e) => {
            tracing::error!(
                module = "webp_worker",
                media_id = %job.media_id,
                error = %e,
                "failed to save converted webp"
            );
            let _ = sqlx::query(
                "UPDATE media SET conversion_status = 'failed', conversion_retries = conversion_retries + 1, \
                 conversion_error = ?, updated_at = datetime('now') WHERE id = ?"
            )
            .bind(format!("{}", e))
            .bind(&job.media_id)
            .execute(pool)
            .await;
            return;
        }
    }

    // Step 3: 更新 DB —— 标记已转换（保留原 mime_type/size_bytes，由 handler 按协商选择返回）
    if let Err(e) = sqlx::query(
        "UPDATE media SET conversion_status = 'converted', conversion_retries = 0, \
         conversion_error = NULL, updated_at = datetime('now') WHERE id = ?",
    )
    .bind(&job.media_id)
    .execute(pool)
    .await
    {
        tracing::error!(
            module = "webp_worker",
            media_id = %job.media_id,
            error = %e,
            "failed to update DB after conversion"
        );
    } else {
        tracing::info!(
            module = "webp_worker",
            media_id = %job.media_id,
            bytes = webp_len,
            "converted to WebP"
        );
    }
}
