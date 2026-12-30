-- Stores user emails lowercased and makes them unique case-insensitively, so two accounts can no
-- longer differ only by case (login looks up LOWER(email)). Fails if such a pair already exists:
-- merge or rename one account first.
UPDATE users SET email = LOWER(TRIM(email)) WHERE email IS NOT NULL AND email <> LOWER(TRIM(email));
CREATE UNIQUE INDEX IF NOT EXISTS idx_users_email_lower ON users (LOWER(email)) WHERE email IS NOT NULL;
