CREATE TABLE read_positions (
    user_id UUID NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    context_kind TEXT NOT NULL CHECK (context_kind IN ('channel', 'direct', 'group')),
    context_id UUID NOT NULL,
    last_read_at_ms BIGINT NOT NULL CHECK (last_read_at_ms >= 0),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    PRIMARY KEY (user_id, context_kind, context_id)
);

CREATE INDEX read_positions_user_id_index ON read_positions (user_id);
