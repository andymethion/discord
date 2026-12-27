CREATE TABLE saved_messages (
    user_id UUID NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    kind TEXT NOT NULL CHECK (kind IN ('channel', 'direct', 'group')),
    context_id UUID NOT NULL,
    message_id UUID NOT NULL,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    PRIMARY KEY (user_id, kind, context_id, message_id)
);

CREATE INDEX saved_messages_user_created_index ON saved_messages (user_id, created_at DESC);
