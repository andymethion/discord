DO $$
DECLARE
    constraint_name TEXT;
BEGIN
    SELECT conname INTO constraint_name
    FROM pg_constraint
    WHERE conrelid = 'channels'::regclass
      AND contype = 'c'
      AND pg_get_constraintdef(oid) LIKE '%kind%';
    IF constraint_name IS NOT NULL THEN
        EXECUTE 'ALTER TABLE channels DROP CONSTRAINT ' || quote_ident(constraint_name);
    END IF;
END $$;

ALTER TABLE channels
    ADD CONSTRAINT channels_kind_check CHECK (kind IN ('text', 'thread', 'forum', 'voice'));

CREATE TABLE voice_presences (
    channel_id UUID NOT NULL REFERENCES channels(id) ON DELETE CASCADE,
    user_id UUID NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    joined_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    PRIMARY KEY (channel_id, user_id)
);

CREATE INDEX voice_presences_user_id_index ON voice_presences (user_id);
