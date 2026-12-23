-- What records said before they were changed. Stock includes the names of its places, which may be
-- renamed or removed later.
CREATE TABLE record_versions (
    id        BLOB PRIMARY KEY NOT NULL,
    record_id BLOB NOT NULL REFERENCES records (id) ON DELETE CASCADE,
    text      TEXT NOT NULL,
    context   TEXT,
    stock     TEXT NOT NULL,
    saved_at  TEXT NOT NULL
) STRICT;

CREATE INDEX record_versions_by_record ON record_versions (record_id, id);
