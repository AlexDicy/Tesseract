-- Apps that are connected already do not get these, because nobody has agreed to it.
ALTER TABLE access_tokens ADD COLUMN can_delete_and_restore BOOLEAN NOT NULL DEFAULT FALSE;
ALTER TABLE access_tokens ADD COLUMN can_move BOOLEAN NOT NULL DEFAULT FALSE;
