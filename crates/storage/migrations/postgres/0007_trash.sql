-- When a record was moved to the trash, where it stays for some time.
ALTER TABLE records ADD COLUMN deleted_at TIMESTAMPTZ;

CREATE INDEX records_in_trash ON records (deleted_at) WHERE deleted_at IS NOT NULL;
