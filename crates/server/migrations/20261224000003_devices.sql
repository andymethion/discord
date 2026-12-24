CREATE TABLE devices (
    id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    user_id UUID NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    name TEXT NOT NULL CHECK (char_length(name) BETWEEN 1 AND 64),
    signing_public_key TEXT NOT NULL CHECK (char_length(signing_public_key) > 0),
    encryption_public_key TEXT NOT NULL CHECK (char_length(encryption_public_key) > 0),
    created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    last_seen_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    revoked_at TIMESTAMPTZ
);

CREATE INDEX devices_user_id_index ON devices (user_id);

ALTER TABLE sessions
    ADD COLUMN device_id UUID REFERENCES devices(id) ON DELETE SET NULL;
