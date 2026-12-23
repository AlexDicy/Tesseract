-- The workspaces that an app may use next to the one in access_tokens, where it saves.
CREATE TABLE access_token_workspaces (
    access_token_id BLOB NOT NULL REFERENCES access_tokens (id) ON DELETE CASCADE,
    user_id         BLOB NOT NULL,
    workspace_id    BLOB NOT NULL,
    PRIMARY KEY (access_token_id, workspace_id),
    FOREIGN KEY (user_id, workspace_id)
        REFERENCES memberships (user_id, workspace_id) ON DELETE CASCADE
) STRICT, WITHOUT ROWID;

CREATE INDEX access_token_workspaces_by_membership
    ON access_token_workspaces (user_id, workspace_id);
