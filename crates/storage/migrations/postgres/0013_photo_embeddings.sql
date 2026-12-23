-- What is visible in a photo, apart from `embeddings`, because another model calculates it.
CREATE TABLE photo_embeddings (
    photo_id UUID PRIMARY KEY NOT NULL REFERENCES photos (id) ON DELETE CASCADE,
    model    TEXT NOT NULL,
    vector   vector NOT NULL
);

ALTER TABLE photos ADD COLUMN embedding_attempts BIGINT NOT NULL DEFAULT 0;
