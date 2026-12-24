CREATE TABLE message_index (
    message_id UUID PRIMARY KEY,
    channel_id UUID NOT NULL,
    server_id UUID NOT NULL,
    author_id UUID NOT NULL,
    body TEXT NOT NULL,
    created_at_ms BIGINT NOT NULL,
    search_vector TSVECTOR NOT NULL
);

CREATE INDEX message_index_search_vector_index ON message_index USING GIN (search_vector);
CREATE INDEX message_index_server_channel_index ON message_index (server_id, channel_id);
