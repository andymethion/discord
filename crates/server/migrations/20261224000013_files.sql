CREATE TABLE files (
    id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    uploader_id UUID NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    bucket TEXT NOT NULL CHECK (char_length(bucket) BETWEEN 1 AND 63),
    object_key TEXT NOT NULL UNIQUE CHECK (char_length(object_key) BETWEEN 1 AND 1024),
    content_type TEXT,
    size_bytes BIGINT CHECK (size_bytes IS NULL OR size_bytes >= 0),
    checksum_sha256 TEXT,
    context_kind TEXT NOT NULL CHECK (context_kind IN ('channel', 'direct', 'group')),
    context_id UUID NOT NULL,
    message_id UUID,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now()
);

CREATE INDEX files_uploader_id_index ON files (uploader_id);
CREATE INDEX files_context_index ON files (context_kind, context_id);
