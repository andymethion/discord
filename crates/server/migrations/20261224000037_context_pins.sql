ALTER TABLE pinned_messages DROP CONSTRAINT pinned_messages_channel_id_fkey;
ALTER TABLE pinned_messages DROP CONSTRAINT pinned_messages_kind_check;
ALTER TABLE pinned_messages ADD CONSTRAINT pinned_messages_kind_check CHECK (kind IN ('text', 'encrypted', 'direct', 'group'));
