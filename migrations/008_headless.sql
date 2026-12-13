CREATE TABLE preview_tokens (
    digest TEXT PRIMARY KEY,
    key_id TEXT NOT NULL REFERENCES api_keys(id) ON DELETE CASCADE,
    post_id TEXT NOT NULL REFERENCES posts(id) ON DELETE CASCADE,
    revision INTEGER NOT NULL,
    expires INTEGER NOT NULL
);
CREATE INDEX preview_expiry ON preview_tokens(expires);
ALTER TABLE media ADD COLUMN source_sha256 TEXT;
ALTER TABLE media ADD COLUMN source_policy TEXT;
CREATE UNIQUE INDEX media_source ON media(source_sha256,source_policy) WHERE deleted_at IS NULL;
