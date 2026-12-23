-- Apps that are connected already do not get these, because nobody has agreed to it.
ALTER TABLE access_tokens ADD COLUMN can_change_texts BOOLEAN NOT NULL DEFAULT FALSE;
ALTER TABLE access_tokens ADD COLUMN can_see_photos BOOLEAN NOT NULL DEFAULT FALSE;
