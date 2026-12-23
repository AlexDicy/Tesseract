CREATE TABLE access_tokens (
    id           BLOB PRIMARY KEY NOT NULL,
    token_hash   BLOB NOT NULL UNIQUE,
    user_id      BLOB NOT NULL,
    workspace_id BLOB NOT NULL,
    name         TEXT NOT NULL,
    read_only    INTEGER NOT NULL,
    created_at   TEXT NOT NULL,
    last_used_at TEXT,
    FOREIGN KEY (user_id, workspace_id)
        REFERENCES memberships (user_id, workspace_id) ON DELETE CASCADE
) STRICT;

CREATE INDEX access_tokens_by_membership ON access_tokens (user_id, workspace_id);
