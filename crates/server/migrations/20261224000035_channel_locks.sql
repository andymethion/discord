CREATE TABLE channel_locks (
    channel_id UUID PRIMARY KEY REFERENCES channels(id) ON DELETE CASCADE,
    locked_by UUID NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    locked_at TIMESTAMPTZ NOT NULL DEFAULT now()
);
