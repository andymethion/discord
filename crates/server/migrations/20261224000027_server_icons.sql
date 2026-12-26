ALTER TABLE servers ADD COLUMN IF NOT EXISTS icon_file_id UUID REFERENCES files(id) ON DELETE SET NULL;

ALTER TABLE files DROP CONSTRAINT IF EXISTS files_context_kind_check;

ALTER TABLE files
    ADD CONSTRAINT files_context_kind_check CHECK (context_kind IN ('channel', 'direct', 'group', 'avatar', 'server'));
