ALTER TABLE channels
    ADD COLUMN is_private BOOLEAN NOT NULL DEFAULT false;

CREATE TABLE channel_members (
    channel_id UUID NOT NULL REFERENCES channels(id) ON DELETE CASCADE,
    user_id UUID NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    PRIMARY KEY (channel_id, user_id)
);

CREATE INDEX channel_members_user_id_index ON channel_members (user_id);
