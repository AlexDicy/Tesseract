CREATE TABLE places (
    id           UUID PRIMARY KEY NOT NULL,
    workspace_id UUID NOT NULL REFERENCES workspaces (id) ON DELETE CASCADE,
    parent_id    UUID REFERENCES places (id),
    name         TEXT NOT NULL,
    name_lower   TEXT NOT NULL,
    latitude     DOUBLE PRECISION,
    longitude    DOUBLE PRECISION,
    CHECK ((latitude IS NULL) = (longitude IS NULL)),
    CHECK (latitude IS NULL OR parent_id IS NULL)
);

CREATE INDEX places_by_workspace ON places (workspace_id);
CREATE UNIQUE INDEX places_by_name ON places (parent_id, name_lower);
CREATE UNIQUE INDEX outermost_places_by_name ON places (workspace_id, name_lower)
    WHERE parent_id IS NULL;

-- A record with stock is an item.
CREATE TABLE stock (
    record_id UUID NOT NULL REFERENCES records (id) ON DELETE CASCADE,
    position  BIGINT NOT NULL,
    place_id  UUID REFERENCES places (id),
    count     BIGINT NOT NULL,
    PRIMARY KEY (record_id, position)
);

CREATE INDEX stock_by_place ON stock (place_id, record_id);

-- Photos without a record are deleted after some days, together with their files.
CREATE TABLE photos (
    id           UUID PRIMARY KEY NOT NULL,
    workspace_id UUID NOT NULL REFERENCES workspaces (id) ON DELETE CASCADE,
    record_id    UUID REFERENCES records (id) ON DELETE SET NULL,
    position     BIGINT,
    is_complete  BOOLEAN NOT NULL,
    created_at   TIMESTAMPTZ NOT NULL
);

CREATE INDEX photos_by_record ON photos (record_id);
