CREATE TABLE channel_slowmodes (
    channel_id UUID PRIMARY KEY REFERENCES channels(id) ON DELETE CASCADE,
    seconds INTEGER NOT NULL CHECK (seconds > 0 AND seconds <= 21600),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT now()
);

CREATE TABLE channel_last_sent (
    channel_id UUID NOT NULL REFERENCES channels(id) ON DELETE CASCADE,
    user_id UUID NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    last_sent_at_ms BIGINT NOT NULL,
    PRIMARY KEY (channel_id, user_id)
);
