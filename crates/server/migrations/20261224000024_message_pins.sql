CREATE TABLE IF NOT EXISTS pinned_messages (
    channel_id UUID NOT NULL REFERENCES channels(id) ON DELETE CASCADE,
    message_id UUID NOT NULL,
    kind TEXT NOT NULL CHECK (kind IN ('text', 'encrypted')),
    pinned_by UUID NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    PRIMARY KEY (channel_id, message_id)
);

CREATE INDEX IF NOT EXISTS pinned_messages_channel_idx ON pinned_messages (channel_id, created_at DESC);
