-- CalDAV access for native calendar apps (iOS/macOS Calendar, Android via DAVx5).
-- Adds the calendars:caldav permission, the calendar_manager system role, per-device app
-- passwords (caldav_app_passwords) and single-use configuration-profile tickets
-- (caldav_profile_tickets). Which calendars a user sees over CalDAV is still decided by
-- calendar_group_access; the role only unlocks the protocol.

SET lock_timeout = '5s';

CREATE TABLE IF NOT EXISTS caldav_app_passwords (
    id UUID PRIMARY KEY DEFAULT uuid_generate_v4(),
    user_id UUID NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    name VARCHAR(100) NOT NULL,
    -- Argon2 hash of the password; token_lookup (SHA-256) finds the row without a scan.
    token_hash TEXT NOT NULL,
    token_lookup TEXT NOT NULL UNIQUE,
    token_prefix VARCHAR(8) NOT NULL,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    last_used_at TIMESTAMPTZ,
    last_used_ip INET,
    revoked_at TIMESTAMPTZ
);

CREATE INDEX IF NOT EXISTS idx_caldav_app_passwords_active_user
    ON caldav_app_passwords (user_id) WHERE revoked_at IS NULL;

CREATE TABLE IF NOT EXISTS caldav_profile_tickets (
    -- SHA-256 of the ticket; the plaintext only lives in the URL handed to the user.
    ticket_lookup TEXT PRIMARY KEY,
    user_id UUID NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    name VARCHAR(100) NOT NULL,
    expires_at TIMESTAMPTZ NOT NULL,
    used_at TIMESTAMPTZ,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE INDEX IF NOT EXISTS idx_caldav_profile_tickets_user_id ON caldav_profile_tickets (user_id);

-- Permission and role ----------------------------------------------------------------------

INSERT INTO permissions (name, description) VALUES
    ('calendars:caldav', 'Subscribe to accessible internal calendars in native calendar apps (CalDAV)')
ON CONFLICT (name) DO NOTHING;

INSERT INTO roles (name, description, is_system) VALUES
    ('calendar_manager', 'Interne Kalender in Kalender-Apps (iOS, Android/DAVx5) abonnieren und bearbeiten', true)
ON CONFLICT (name) DO NOTHING;

INSERT INTO role_permissions (role_id, permission_id)
SELECT r.id, p.id
FROM roles r
JOIN (VALUES
    ('admin', 'calendars:caldav'),
    ('calendar_manager', 'calendars:caldav')
) AS grants(role_name, permission_name) ON grants.role_name = r.name
JOIN permissions p ON p.name = grants.permission_name
ON CONFLICT DO NOTHING;
