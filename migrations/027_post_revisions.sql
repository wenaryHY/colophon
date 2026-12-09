-- 文章修订历史：全量快照（含 content_html，避免回滚时重新渲染）
-- 保留策略：FIFO，数量由 settings.post_revision_max_count 控制（0 = 不限）
CREATE TABLE IF NOT EXISTS post_revisions (
    id              TEXT PRIMARY KEY NOT NULL,
    post_id         TEXT NOT NULL,
    title           TEXT NOT NULL,
    content_md      TEXT NOT NULL,
    content_html    TEXT NOT NULL,
    author_id       TEXT NOT NULL,
    revision_number INTEGER NOT NULL,
    created_at      TEXT NOT NULL DEFAULT (datetime('now')),
    FOREIGN KEY (post_id) REFERENCES posts(id) ON DELETE CASCADE,
    FOREIGN KEY (author_id) REFERENCES users(id)
);

CREATE INDEX IF NOT EXISTS idx_revisions_post_id ON post_revisions(post_id);
CREATE INDEX IF NOT EXISTS idx_revisions_post_created ON post_revisions(post_id, created_at DESC);

INSERT OR IGNORE INTO settings (key, value) VALUES ('post_revision_max_count', '10');
