-- Only for apps that sign in with OAuth, and empty for access tokens that a person created.
ALTER TABLE access_tokens ADD COLUMN client_id TEXT;
ALTER TABLE access_tokens ADD COLUMN expires_at TIMESTAMPTZ;
ALTER TABLE access_tokens ADD COLUMN refresh_hash BYTEA;
ALTER TABLE access_tokens ADD COLUMN previous_refresh_hash BYTEA;
ALTER TABLE access_tokens ADD COLUMN refresh_seed BYTEA;
ALTER TABLE access_tokens ADD COLUMN refreshed_at TIMESTAMPTZ;

CREATE UNIQUE INDEX access_tokens_by_refresh_hash ON access_tokens (refresh_hash);
CREATE UNIQUE INDEX access_tokens_by_previous_refresh_hash ON access_tokens (previous_refresh_hash);
