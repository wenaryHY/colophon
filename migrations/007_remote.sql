-- Updating only the revision must not double-apply the FTS delete/insert.
DROP TRIGGER posts_fts_update;
CREATE TRIGGER IF NOT EXISTS posts_fts_update AFTER UPDATE OF title, content_md ON posts BEGIN
    INSERT INTO posts_fts(posts_fts, rowid, title, content_md) VALUES('delete', old.rowid, old.title, old.content_md);
    INSERT INTO posts_fts(rowid, title, content_md) VALUES (new.rowid, new.title, new.content_md);
END;

ALTER TABLE posts ADD COLUMN revision INTEGER NOT NULL DEFAULT 1;
CREATE TRIGGER posts_revision AFTER UPDATE ON posts
WHEN NEW.revision = OLD.revision
BEGIN
    UPDATE posts SET revision = OLD.revision + 1 WHERE id = NEW.id;
END;

CREATE TABLE remote_site (id TEXT PRIMARY KEY);
INSERT INTO remote_site VALUES (lower(hex(randomblob(16))));
CREATE TABLE draft_creations (
    owner TEXT NOT NULL, nonce TEXT NOT NULL, post_id TEXT NOT NULL,
    PRIMARY KEY(owner, nonce)
);
