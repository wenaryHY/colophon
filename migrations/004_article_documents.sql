ALTER TABLE posts ADD COLUMN content_document TEXT
CHECK (content_document IS NULL OR json_valid(content_document));

ALTER TABLE post_revisions ADD COLUMN content_document TEXT
CHECK (content_document IS NULL OR json_valid(content_document));
