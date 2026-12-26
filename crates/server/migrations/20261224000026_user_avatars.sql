ALTER TABLE users ADD COLUMN IF NOT EXISTS avatar_file_id UUID REFERENCES files(id) ON DELETE SET NULL;

DO $$
DECLARE
    constraint_name TEXT;
BEGIN
    SELECT conname INTO constraint_name
    FROM pg_constraint
    WHERE conrelid = 'files'::regclass
      AND contype = 'c'
      AND pg_get_constraintdef(oid) LIKE '%channel%';
    IF constraint_name IS NOT NULL THEN
        EXECUTE 'ALTER TABLE files DROP CONSTRAINT ' || quote_ident(constraint_name);
    END IF;
END $$;

ALTER TABLE files
    ADD CONSTRAINT files_context_kind_check CHECK (context_kind IN ('channel', 'direct', 'group', 'avatar'));
