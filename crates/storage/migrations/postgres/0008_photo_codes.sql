ALTER TABLE photos ADD COLUMN is_read BOOLEAN NOT NULL DEFAULT FALSE;
ALTER TABLE photos ADD COLUMN read_attempts BIGINT NOT NULL DEFAULT 0;

CREATE INDEX unread_photos ON photos (id) WHERE NOT is_read;

-- What was read from a photo, apart from what the person wrote.
CREATE TABLE photo_codes (
    id       UUID PRIMARY KEY NOT NULL,
    photo_id UUID NOT NULL REFERENCES photos (id) ON DELETE CASCADE,
    position BIGINT NOT NULL,
    format   TEXT NOT NULL,
    text     TEXT NOT NULL,
    -- Only its letters and digits, in lower case, to find a part of it.
    folded   TEXT NOT NULL
);

CREATE INDEX photo_codes_by_photo ON photo_codes (photo_id);
