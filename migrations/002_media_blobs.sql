CREATE TABLE IF NOT EXISTS media_blobs (
    storage_path TEXT PRIMARY KEY NOT NULL,
    data         BLOB NOT NULL,
    content_type TEXT NOT NULL DEFAULT 'application/octet-stream',
    size_bytes   INTEGER NOT NULL,
    created_at   TEXT NOT NULL DEFAULT (datetime('now')),
    updated_at   TEXT NOT NULL DEFAULT (datetime('now'))
);
