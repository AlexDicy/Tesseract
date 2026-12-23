-- Only for apps that sign in with OAuth, and empty for access tokens that a person created.
ALTER TABLE access_tokens ADD COLUMN client_id TEXT;
ALTER TABLE access_tokens ADD COLUMN expires_at TEXT;
ALTER TABLE access_tokens ADD COLUMN refresh_hash BLOB;
ALTER TABLE access_tokens ADD COLUMN previous_refresh_hash BLOB;
ALTER TABLE access_tokens ADD COLUMN refresh_seed BLOB;
ALTER TABLE access_tokens ADD COLUMN refreshed_at TEXT;

CREATE UNIQUE INDEX access_tokens_by_refresh_hash ON access_tokens (refresh_hash);
CREATE UNIQUE INDEX access_tokens_by_previous_refresh_hash ON access_tokens (previous_refresh_hash);
