-- Apps that are connected already do not get these, because nobody has agreed to it.
ALTER TABLE access_tokens ADD COLUMN can_delete_and_restore INTEGER NOT NULL DEFAULT 0;
ALTER TABLE access_tokens ADD COLUMN can_move INTEGER NOT NULL DEFAULT 0;
