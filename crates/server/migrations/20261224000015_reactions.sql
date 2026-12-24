CREATE TABLE reactions (
    user_id UUID NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    context_kind TEXT NOT NULL CHECK (context_kind IN ('channel', 'direct', 'group')),
    context_id UUID NOT NULL,
    message_id UUID NOT NULL,
    emoji TEXT NOT NULL CHECK (char_length(emoji) BETWEEN 1 AND 16),
    created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    PRIMARY KEY (user_id, context_kind, context_id, message_id, emoji)
);

CREATE INDEX reactions_context_index ON reactions (context_kind, context_id, message_id);
