-- Keep dashboard counts and date-range reads independent of article body size.
CREATE INDEX IF NOT EXISTS idx_posts_active_summary
    ON posts(status, published_at DESC, id)
    WHERE deleted_at IS NULL AND content_type = 'post' AND status <> 'trashed';
CREATE INDEX IF NOT EXISTS idx_posts_active_category
    ON posts(category_id, content_type, status, pinned DESC, published_at DESC, created_at DESC, id DESC)
    WHERE deleted_at IS NULL;
CREATE INDEX IF NOT EXISTS idx_posts_latest_draft
    ON posts(updated_at DESC, id)
    WHERE deleted_at IS NULL AND content_type = 'post' AND status = 'draft';
CREATE INDEX IF NOT EXISTS idx_post_tags_tag_post ON post_tags(tag_id, post_id);
