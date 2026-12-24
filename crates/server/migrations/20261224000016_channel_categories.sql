CREATE TABLE channel_categories (
    id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    server_id UUID NOT NULL REFERENCES servers(id) ON DELETE CASCADE,
    name TEXT NOT NULL CHECK (char_length(name) BETWEEN 1 AND 100),
    position INTEGER NOT NULL DEFAULT 0,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now()
);

CREATE INDEX channel_categories_server_position_index
    ON channel_categories (server_id, position);

ALTER TABLE channels
    ADD COLUMN category_id UUID REFERENCES channel_categories(id) ON DELETE SET NULL;

CREATE INDEX channels_category_index ON channels (category_id);
