ALTER TABLE users ADD COLUMN is_administrator BOOLEAN NOT NULL DEFAULT FALSE;

-- Whoever set up the install added themselves first, and ids are in the order of creation.
UPDATE users SET is_administrator = TRUE WHERE id = (SELECT id FROM users ORDER BY id LIMIT 1);
