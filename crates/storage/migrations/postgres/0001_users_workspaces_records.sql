CREATE EXTENSION IF NOT EXISTS vector;

CREATE TABLE users (
    id         UUID PRIMARY KEY NOT NULL,
    name       TEXT NOT NULL,
    name_lower TEXT NOT NULL UNIQUE
);

CREATE TABLE workspaces (
    id   UUID PRIMARY KEY NOT NULL,
    name TEXT NOT NULL
);

CREATE TABLE memberships (
    user_id      UUID NOT NULL REFERENCES users (id) ON DELETE CASCADE,
    workspace_id UUID NOT NULL REFERENCES workspaces (id) ON DELETE CASCADE,
    role         TEXT NOT NULL CHECK (role IN ('reader', 'editor', 'owner')),
    PRIMARY KEY (user_id, workspace_id)
);

CREATE TABLE records (
    id           UUID PRIMARY KEY NOT NULL,
    workspace_id UUID NOT NULL REFERENCES workspaces (id) ON DELETE CASCADE,
    text         TEXT NOT NULL,
    context      TEXT,
    created_at   TIMESTAMPTZ NOT NULL,
    updated_at   TIMESTAMPTZ NOT NULL
);

CREATE INDEX records_by_workspace ON records (workspace_id, created_at, id);

CREATE TABLE record_words (
    workspace_id UUID NOT NULL REFERENCES workspaces (id) ON DELETE CASCADE,
    word         TEXT NOT NULL,
    record_id    UUID NOT NULL REFERENCES records (id) ON DELETE CASCADE,
    PRIMARY KEY (workspace_id, word, record_id)
);

CREATE INDEX record_words_by_record ON record_words (record_id);

-- A record has vectors of two models while the model is being changed.
CREATE TABLE embeddings (
    record_id UUID NOT NULL REFERENCES records (id) ON DELETE CASCADE,
    model     TEXT NOT NULL,
    vector    vector NOT NULL,
    PRIMARY KEY (record_id, model)
);
