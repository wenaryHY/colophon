ALTER TABLE posts
ADD COLUMN blocks TEXT NOT NULL DEFAULT '[]'
CHECK (json_valid(blocks) AND json_type(blocks) = 'array');
