CREATE TABLE places (
    id           BLOB PRIMARY KEY NOT NULL,
    workspace_id BLOB NOT NULL REFERENCES workspaces (id) ON DELETE CASCADE,
    parent_id    BLOB REFERENCES places (id),
    name         TEXT NOT NULL,
    name_lower   TEXT NOT NULL,
    latitude     REAL,
    longitude    REAL,
    CHECK ((latitude IS NULL) = (longitude IS NULL)),
    CHECK (latitude IS NULL OR parent_id IS NULL)
) STRICT;

CREATE INDEX places_by_workspace ON places (workspace_id);
CREATE UNIQUE INDEX places_by_name ON places (parent_id, name_lower);
CREATE UNIQUE INDEX outermost_places_by_name ON places (workspace_id, name_lower)
    WHERE parent_id IS NULL;

-- A record with stock is an item.
CREATE TABLE stock (
    record_id BLOB NOT NULL REFERENCES records (id) ON DELETE CASCADE,
    position  INTEGER NOT NULL,
    place_id  BLOB REFERENCES places (id),
    count     INTEGER NOT NULL,
    PRIMARY KEY (record_id, position)
) STRICT;

CREATE INDEX stock_by_place ON stock (place_id, record_id);

-- Photos without a record are deleted after some days, together with their files.
CREATE TABLE photos (
    id           BLOB PRIMARY KEY NOT NULL,
    workspace_id BLOB NOT NULL REFERENCES workspaces (id) ON DELETE CASCADE,
    record_id    BLOB REFERENCES records (id) ON DELETE SET NULL,
    position     INTEGER,
    is_complete  INTEGER NOT NULL,
    created_at   TEXT NOT NULL
) STRICT;

CREATE INDEX photos_by_record ON photos (record_id);
