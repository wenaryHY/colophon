//! Incremental BLOB reads for video responses. Never materialize the data column.
use bytes::Bytes;
use futures_util::stream;
use libsqlite3_sys as ffi;
use sqlx::{SqlitePool, sqlite::LockedSqliteHandle};
use std::io;

use crate::{infra::storage::traits::StreamSource, shared::error::AppResult};

const CHUNK: u64 = 128 * 1024;

/// Seeking through overflow pages with mmap enabled can fault the entire
/// prefix into RSS. Keep the normal query pool's mmap and cache policies.
pub(super) async fn reader_pool(pool: &SqlitePool) -> AppResult<SqlitePool> {
    let mmap = sqlx::query_scalar::<_, i64>("PRAGMA mmap_size")
        .fetch_optional(pool)
        .await?
        .unwrap_or_default();
    if mmap == 0 {
        // This also covers in-memory databases, which cannot be reopened by path.
        return Ok(pool.clone());
    }
    let options = pool
        .connect_options()
        .as_ref()
        .clone()
        .create_if_missing(false)
        .read_only(true)
        .pragma("mmap_size", "0")
        .pragma("cache_size", "-512");
    Ok(sqlx::sqlite::SqlitePoolOptions::new()
        .max_connections(2)
        .idle_timeout(std::time::Duration::from_secs(30))
        .connect_lazy_with(options))
}

pub(super) async fn open(pool: SqlitePool, key: String) -> AppResult<Option<StreamSource>> {
    // SQLite can compute length(BLOB) without reading the BLOB payload.
    let Some((id, size)) = sqlx::query_as::<_, (i64, i32)>(
        "SELECT rowid, length(data) FROM media_blobs WHERE storage_path = ?",
    )
    .bind(&key)
    .fetch_optional(&pool)
    .await?
    else {
        return Ok(None);
    };
    let blob = Blob {
        pool,
        key,
        id,
        size,
    };
    Ok(Some(StreamSource::new(
        u64::try_from(size).map_err(io::Error::other)?,
        move |span| async move {
            Ok(stream::try_unfold(
                (blob, span),
                |(blob, mut span)| async move {
                    if span.is_empty() {
                        return Ok(None);
                    }
                    let count = (span.end - span.start).min(CHUNK);
                    let bytes = blob
                        .chunk(span.start, count)
                        .await
                        .map_err(io::Error::other)?;
                    span.start += count;
                    Ok(Some((bytes, (blob, span))))
                },
            ))
        },
    )))
}

struct Blob {
    pool: SqlitePool,
    key: String,
    id: i64,
    size: i32,
}

impl Blob {
    async fn chunk(&self, offset: u64, count: u64) -> AppResult<Bytes> {
        // The rowid may be reused after deletion. Check the key and read the
        // handle in one snapshot. Release the pool slot before yielding bytes.
        let mut tx = self.pool.begin().await?;
        let id = sqlx::query_scalar::<_, i64>(
            "SELECT rowid FROM media_blobs WHERE storage_path = ? AND rowid = ? AND length(data) = ?"
        )
        .bind(&self.key)
        .bind(self.id)
        .bind(self.size)
        .fetch_one(&mut *tx)
        .await?;
        let offset = i32::try_from(offset).map_err(io::Error::other)?;
        let count = i32::try_from(count).map_err(io::Error::other)?;
        let (tx, bytes) = tokio::task::spawn_blocking(move || {
            let mut lock = tokio::runtime::Handle::current().block_on(tx.lock_handle())?;
            let bytes = read_chunk(&mut lock, id, offset, count)?;
            drop(lock);
            Ok::<_, crate::shared::error::AppError>((tx, bytes))
        })
        .await
        .map_err(io::Error::other)??;
        tx.commit().await?;
        Ok(bytes)
    }
}

fn read_chunk(
    lock: &mut LockedSqliteHandle<'_>,
    id: i64,
    offset: i32,
    count: i32,
) -> io::Result<Bytes> {
    let mut bytes = vec![0; usize::try_from(count).map_err(io::Error::other)?];
    let mut blob = std::ptr::null_mut();
    // SAFETY: SQLx excludes its worker while the lock is held. All C strings
    // are static and the output handle is used only on success, on this thread.
    let status = unsafe {
        ffi::sqlite3_blob_open(
            lock.as_raw_handle().as_ptr(),
            c"main".as_ptr(),
            c"media_blobs".as_ptr(),
            c"data".as_ptr(),
            id,
            0,
            &raw mut blob,
        )
    };
    if status != ffi::SQLITE_OK {
        return Err(io::Error::other(format!(
            "SQLite BLOB open failed ({status})"
        )));
    }
    // SAFETY: the buffer is writable for exactly count bytes. SQLite checks
    // the offset and length. Close once, including when the read fails.
    let (read, close) = unsafe {
        let read = ffi::sqlite3_blob_read(blob, bytes.as_mut_ptr().cast(), count, offset);
        (read, ffi::sqlite3_blob_close(blob))
    };
    if read != ffi::SQLITE_OK || close != ffi::SQLITE_OK {
        return Err(io::Error::other(format!(
            "SQLite BLOB read failed ({read}, {close})"
        )));
    }
    Ok(Bytes::from(bytes))
}
