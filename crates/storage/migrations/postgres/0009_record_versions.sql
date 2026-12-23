-- What records said before they were changed. Stock includes the names of its places, which may be
-- renamed or removed later.
CREATE TABLE record_versions (
    id        UUID PRIMARY KEY NOT NULL,
    record_id UUID NOT NULL REFERENCES records (id) ON DELETE CASCADE,
    text      TEXT NOT NULL,
    context   TEXT,
    stock     JSONB NOT NULL,
    saved_at  TIMESTAMPTZ NOT NULL
);

CREATE INDEX record_versions_by_record ON record_versions (record_id, id);
