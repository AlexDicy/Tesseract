CREATE TABLE users (
    id   BLOB PRIMARY KEY NOT NULL,
    name TEXT NOT NULL UNIQUE COLLATE NOCASE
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
) STRICT, WITHOUT ROWID;

-- SQLite may renumber rows without an explicit number, which would mix up record_words.
CREATE TABLE records (
    number       INTEGER PRIMARY KEY,
    id           BLOB NOT NULL UNIQUE,
    workspace_id BLOB NOT NULL REFERENCES workspaces (id) ON DELETE CASCADE,
    text         TEXT NOT NULL,
    context      TEXT,
    created_at   TEXT NOT NULL,
    updated_at   TEXT NOT NULL
) STRICT;

CREATE INDEX records_by_workspace ON records (workspace_id, id);

CREATE TABLE embeddings (
    record_id BLOB PRIMARY KEY NOT NULL REFERENCES records (id) ON DELETE CASCADE,
    model     TEXT NOT NULL,
    vector    BLOB NOT NULL
) STRICT;

-- Reads the text from records. The triggers keep it up to date.
CREATE VIRTUAL TABLE record_words USING fts5 (
    text,
    context,
    content = 'records',
    content_rowid = 'number',
    tokenize = 'unicode61 remove_diacritics 2'
);

CREATE TRIGGER record_words_insert AFTER INSERT ON records BEGIN
    INSERT INTO record_words (rowid, text, context) VALUES (new.number, new.text, new.context);
END;

CREATE TRIGGER record_words_delete AFTER DELETE ON records BEGIN
    INSERT INTO record_words (record_words, rowid, text, context)
    VALUES ('delete', old.number, old.text, old.context);
END;

CREATE TRIGGER record_words_update AFTER UPDATE OF text, context ON records BEGIN
    INSERT INTO record_words (record_words, rowid, text, context)
    VALUES ('delete', old.number, old.text, old.context);
    INSERT INTO record_words (rowid, text, context) VALUES (new.number, new.text, new.context);
END;
