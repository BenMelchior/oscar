-- Activities (Schulung / Übung / Wartung) per group with attendance and one-click surveys.
-- Adds activity_categories, activities, activity_participants, activity_survey_tokens, the
-- activities:* permissions and the activity_manager system role.

-- The FK definitions briefly lock users, groups and calendars; give up instead of queueing
-- behind a long transaction (the file is idempotent and can be re-run).
SET lock_timeout = '5s';

CREATE TABLE IF NOT EXISTS activity_categories (
    id UUID PRIMARY KEY DEFAULT uuid_generate_v4(),
    name VARCHAR(100) NOT NULL,
    sort_order INT NOT NULL DEFAULT 0,
    is_active BOOLEAN NOT NULL DEFAULT true,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE UNIQUE INDEX IF NOT EXISTS idx_activity_categories_name_unique
    ON activity_categories (LOWER(name));

INSERT INTO activity_categories (name, sort_order)
SELECT v.name, v.sort_order
FROM (VALUES ('Schulung', 10), ('Übung', 20), ('Wartung', 30)) AS v(name, sort_order)
WHERE NOT EXISTS (
    SELECT 1 FROM activity_categories c WHERE LOWER(c.name) = LOWER(v.name)
);

CREATE TABLE IF NOT EXISTS activities (
    id UUID PRIMARY KEY DEFAULT uuid_generate_v4(),
    category_id UUID NOT NULL REFERENCES activity_categories(id) ON DELETE RESTRICT,
    group_id UUID NOT NULL REFERENCES groups(id) ON DELETE RESTRICT,
    description TEXT,
    start_at TIMESTAMPTZ NOT NULL,
    end_at TIMESTAMPTZ NOT NULL,
    calendar_id UUID REFERENCES calendars(id) ON DELETE SET NULL,
    calendar_event_uid TEXT,
    survey_state VARCHAR(12) NOT NULL DEFAULT 'not_started'
        CHECK (survey_state IN ('not_started', 'open', 'closed')),
    -- Scheduled automatic opening; cleared once the survey has been opened or was skipped.
    survey_opens_at TIMESTAMPTZ,
    survey_opened_at TIMESTAMPTZ,
    -- start_at minus ACTIVITY_SURVEY_CLOSE_HOURS_BEFORE_START, set when the survey opens.
    survey_closes_at TIMESTAMPTZ,
    survey_closed_at TIMESTAMPTZ,
    closed_at TIMESTAMPTZ,
    closed_by UUID REFERENCES users(id) ON DELETE SET NULL,
    created_by UUID REFERENCES users(id) ON DELETE SET NULL,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    CONSTRAINT activities_end_after_start CHECK (end_at > start_at)
);

CREATE INDEX IF NOT EXISTS idx_activities_group_start ON activities (group_id, start_at DESC);
CREATE INDEX IF NOT EXISTS idx_activities_start_at ON activities (start_at);
CREATE INDEX IF NOT EXISTS idx_activities_category_id ON activities (category_id);
CREATE INDEX IF NOT EXISTS idx_activities_calendar_id ON activities (calendar_id);
CREATE INDEX IF NOT EXISTS idx_activities_survey_opens_due ON activities (survey_opens_at)
    WHERE survey_state = 'not_started' AND survey_opens_at IS NOT NULL AND closed_at IS NULL;
CREATE INDEX IF NOT EXISTS idx_activities_survey_closes_due ON activities (survey_closes_at)
    WHERE survey_state = 'open';

CREATE TABLE IF NOT EXISTS activity_participants (
    activity_id UUID NOT NULL REFERENCES activities(id) ON DELETE CASCADE,
    user_id UUID NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    state VARCHAR(10) NOT NULL CHECK (state IN ('present', 'excused', 'absent')),
    source VARCHAR(10) NOT NULL CHECK (source IN ('manager', 'survey')),
    updated_by UUID REFERENCES users(id) ON DELETE SET NULL,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    PRIMARY KEY (activity_id, user_id)
);

CREATE INDEX IF NOT EXISTS idx_activity_participants_user_id ON activity_participants (user_id);

-- One-click mail links. token_hash is the SHA-256 hex of a 256-bit random token; the plaintext
-- only ever lives in the mail. Rows are replaced whenever a survey (re)opens.
CREATE TABLE IF NOT EXISTS activity_survey_tokens (
    id UUID PRIMARY KEY DEFAULT uuid_generate_v4(),
    activity_id UUID NOT NULL REFERENCES activities(id) ON DELETE CASCADE,
    user_id UUID NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    answer VARCHAR(10) NOT NULL CHECK (answer IN ('present', 'excused')),
    token_hash VARCHAR(64) NOT NULL UNIQUE,
    expires_at TIMESTAMPTZ NOT NULL,
    last_used_at TIMESTAMPTZ,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    UNIQUE (activity_id, user_id, answer)
);

CREATE INDEX IF NOT EXISTS idx_activity_survey_tokens_user_id ON activity_survey_tokens (user_id);

-- Permissions and role ---------------------------------------------------------------------

INSERT INTO permissions (name, description) VALUES
    ('activities:view_all', 'View activities of every group including attendance'),
    ('activities:manage', 'Create and edit activities, run surveys and record attendance'),
    ('activities:manage_categories', 'Manage activity categories')
ON CONFLICT (name) DO NOTHING;

INSERT INTO roles (name, description, is_system) VALUES
    ('activity_manager', 'Aktivitäten (Schulungen, Übungen, Wartungen) anlegen, Umfragen starten und Anwesenheiten erfassen', true)
ON CONFLICT (name) DO NOTHING;

INSERT INTO role_permissions (role_id, permission_id)
SELECT r.id, p.id
FROM roles r
JOIN (VALUES
    ('admin', 'activities:view_all'),
    ('admin', 'activities:manage'),
    ('admin', 'activities:manage_categories'),
    ('activity_manager', 'activities:view_all'),
    ('activity_manager', 'activities:manage')
) AS grants(role_name, permission_name) ON grants.role_name = r.name
JOIN permissions p ON p.name = grants.permission_name
ON CONFLICT DO NOTHING;
