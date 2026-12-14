-- Session previews have no API key. Bind them to the issuing admin's token version.
CREATE TABLE session_preview_tokens (
    digest TEXT PRIMARY KEY NOT NULL,
    user_id TEXT NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    token_version INTEGER NOT NULL,
    post_id TEXT NOT NULL REFERENCES posts(id) ON DELETE CASCADE,
    revision INTEGER NOT NULL,
    expires INTEGER NOT NULL
);
CREATE INDEX session_preview_expiry ON session_preview_tokens(expires);
