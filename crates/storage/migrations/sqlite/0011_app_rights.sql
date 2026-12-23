-- Apps that are connected already do not get these, because nobody has agreed to it.
ALTER TABLE access_tokens ADD COLUMN can_change_texts INTEGER NOT NULL DEFAULT 0;
ALTER TABLE access_tokens ADD COLUMN can_see_photos INTEGER NOT NULL DEFAULT 0;
