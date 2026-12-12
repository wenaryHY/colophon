CREATE INDEX IF NOT EXISTS idx_media_category_active ON media(category, deleted_at, created_at DESC);
