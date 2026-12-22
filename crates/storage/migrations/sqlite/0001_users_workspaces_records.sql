CREATE TABLE users (
    id         BLOB PRIMARY KEY NOT NULL,
    name       TEXT NOT NULL,
    name_lower TEXT NOT NULL UNIQUE
) STRICT;

CREATE TABLE workspaces (
    id   BLOB PRIMARY KEY NOT NULL,
    name TEXT NOT NULL
) STRICT;

CREATE TABLE memberships (
    user_id      BLOB NOT NULL REFERENCES users (id) ON DELETE CASCADE,
    workspace_id BLOB NOT NULL REFERENCES workspaces (id) ON DELETE CASCADE,
    role         TEXT NOT NULL CHECK (role IN ('reader', 'editor', 'owner')),
    PRIMARY KEY (user_id, workspace_id)
) STRICT;

CREATE TABLE records (
    id           BLOB PRIMARY KEY NOT NULL,
    workspace_id BLOB NOT NULL REFERENCES workspaces (id) ON DELETE CASCADE,
    text         TEXT NOT NULL,
    context      TEXT,
    created_at   TEXT NOT NULL,
    updated_at   TEXT NOT NULL
) STRICT;

CREATE INDEX records_by_workspace ON records (workspace_id, created_at, id);

CREATE TABLE record_words (
    workspace_id BLOB NOT NULL REFERENCES workspaces (id) ON DELETE CASCADE,
    word         TEXT NOT NULL,
    record_id    BLOB NOT NULL REFERENCES records (id) ON DELETE CASCADE,
    PRIMARY KEY (workspace_id, word, record_id)
) STRICT;

CREATE INDEX record_words_by_record ON record_words (record_id);

-- A record has vectors of two models while the model is being changed.
CREATE TABLE embeddings (
    record_id BLOB NOT NULL REFERENCES records (id) ON DELETE CASCADE,
    model     TEXT NOT NULL,
    vector    BLOB NOT NULL,
    PRIMARY KEY (record_id, model)
) STRICT;
