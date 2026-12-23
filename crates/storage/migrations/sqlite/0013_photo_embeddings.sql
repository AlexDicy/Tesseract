-- What is visible in a photo, apart from `embeddings`, because another model calculates it.
CREATE TABLE photo_embeddings (
    photo_id BLOB PRIMARY KEY NOT NULL REFERENCES photos (id) ON DELETE CASCADE,
    model    TEXT NOT NULL,
    vector   BLOB NOT NULL
) STRICT;

ALTER TABLE photos ADD COLUMN embedding_attempts INTEGER NOT NULL DEFAULT 0;
