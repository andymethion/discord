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
    ADD CONSTRAINT channels_kind_check CHECK (kind IN ('text', 'thread'));

DO $$
DECLARE
    constraint_name TEXT;
BEGIN
    SELECT conname INTO constraint_name
    FROM pg_constraint
    WHERE conrelid = 'channels'::regclass
      AND contype = 'c'
      AND pg_get_constraintdef(oid) LIKE '%char_length(name)%';
    IF constraint_name IS NOT NULL THEN
        EXECUTE 'ALTER TABLE channels DROP CONSTRAINT ' || quote_ident(constraint_name);
    END IF;
END $$;

ALTER TABLE channels
    ADD CONSTRAINT channels_name_length_check CHECK (char_length(name) BETWEEN 1 AND 100);

ALTER TABLE channels
    ADD COLUMN parent_id UUID REFERENCES channels(id) ON DELETE CASCADE,
    ADD COLUMN thread_root_message_id UUID;

CREATE INDEX channels_parent_index ON channels (parent_id);
