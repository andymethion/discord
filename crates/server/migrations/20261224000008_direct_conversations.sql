CREATE TABLE direct_conversations (
    id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    user_a_id UUID NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    user_b_id UUID NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    CONSTRAINT direct_conversations_pair_ordered CHECK (user_a_id < user_b_id),
    CONSTRAINT direct_conversations_pair_unique UNIQUE (user_a_id, user_b_id)
);

CREATE INDEX direct_conversations_user_b_index ON direct_conversations (user_b_id);

CREATE TABLE direct_welcomes (
    id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    conversation_id UUID NOT NULL REFERENCES direct_conversations(id) ON DELETE CASCADE,
    sender_user_id UUID NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    recipient_user_id UUID NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    welcome_bytes BYTEA NOT NULL,
    commit_bytes BYTEA NOT NULL,
    consumed_at TIMESTAMPTZ,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now()
);

CREATE INDEX direct_welcomes_recipient_pending_index
    ON direct_welcomes (recipient_user_id, consumed_at, created_at);
