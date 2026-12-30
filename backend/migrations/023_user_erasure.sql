-- Erasure of a person's data on request (GDPR Art. 17). users.deleted_at marks an account whose
-- personal data was removed: name, email and handle are replaced, memberships, tokens, devices,
-- avatar and the person's own internship evaluations are deleted. The row itself stays as an
-- anonymous placeholder so that rosters, alarm responses, attendance and evaluations the person
-- gave to others keep their counts without pointing at anyone.

ALTER TABLE users ADD COLUMN IF NOT EXISTS deleted_at TIMESTAMPTZ;

CREATE INDEX IF NOT EXISTS idx_users_deleted_at ON users (deleted_at) WHERE deleted_at IS NOT NULL;
