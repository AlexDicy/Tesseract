CREATE TABLE access_tokens (
    id           UUID PRIMARY KEY NOT NULL,
    token_hash   BYTEA NOT NULL UNIQUE,
    user_id      UUID NOT NULL,
    workspace_id UUID NOT NULL,
    name         TEXT NOT NULL,
    read_only    BOOLEAN NOT NULL,
    created_at   TIMESTAMPTZ NOT NULL,
    last_used_at TIMESTAMPTZ,
    FOREIGN KEY (user_id, workspace_id)
        REFERENCES memberships (user_id, workspace_id) ON DELETE CASCADE
);

CREATE INDEX access_tokens_by_membership ON access_tokens (user_id, workspace_id);
