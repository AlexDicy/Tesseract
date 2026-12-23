ALTER TABLE users ADD COLUMN is_administrator INTEGER NOT NULL DEFAULT 0;

-- Whoever set up the install added themselves first, and ids are in the order of creation.
UPDATE users SET is_administrator = 1 WHERE id = (SELECT id FROM users ORDER BY id LIMIT 1);
