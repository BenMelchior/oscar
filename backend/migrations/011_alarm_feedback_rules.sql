-- Keyword rules for alarm responses (Rückmeldung).
-- Adds alarm_feedback_rules (alarm word, matched trimmed / whitespace-collapsed /
-- case-insensitive) and alarm_feedback_rule_units (the units a rule applies to). A matching
-- rule requests the unit's backup group regardless of the shift status. Records why a backup
-- request was made on alarms (backup_reason / backup_rule_id) and adds the
-- alarm_feedback_rules:manage permission, granted to admin.

-- The FK definitions briefly lock units and alarms; give up instead of queueing behind a long
-- transaction (the file is idempotent and can be re-run).
SET lock_timeout = '5s';

CREATE TABLE IF NOT EXISTS alarm_feedback_rules (
    id UUID PRIMARY KEY DEFAULT uuid_generate_v4(),
    -- Stored trimmed with inner whitespace collapsed; compared with LOWER().
    keyword VARCHAR(100) NOT NULL,
    is_active BOOLEAN NOT NULL DEFAULT true,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE UNIQUE INDEX IF NOT EXISTS idx_alarm_feedback_rules_keyword_unique
    ON alarm_feedback_rules (LOWER(keyword));

CREATE TABLE IF NOT EXISTS alarm_feedback_rule_units (
    rule_id UUID NOT NULL REFERENCES alarm_feedback_rules(id) ON DELETE CASCADE,
    unit_id UUID NOT NULL REFERENCES units(id) ON DELETE CASCADE,
    PRIMARY KEY (rule_id, unit_id)
);

CREATE INDEX IF NOT EXISTS idx_alarm_feedback_rule_units_unit_id
    ON alarm_feedback_rule_units (unit_id);

-- Why the backup group was asked: the shift status (useBackupWhen) or a keyword rule.
ALTER TABLE alarms ADD COLUMN IF NOT EXISTS backup_reason VARCHAR(20)
    CHECK (backup_reason IN ('shift_status', 'keyword_rule'));
ALTER TABLE alarms ADD COLUMN IF NOT EXISTS backup_rule_id UUID
    REFERENCES alarm_feedback_rules(id) ON DELETE SET NULL;

-- Requests made before this migration were all shift-status triggered.
UPDATE alarms SET backup_reason = 'shift_status'
WHERE backup_requested_at IS NOT NULL AND backup_reason IS NULL;

-- Permission -------------------------------------------------------------------------------

INSERT INTO permissions (name, description) VALUES
    ('alarm_feedback_rules:manage', 'Manage alarm words that request the backup group')
ON CONFLICT (name) DO NOTHING;

INSERT INTO role_permissions (role_id, permission_id)
SELECT r.id, p.id
FROM roles r
JOIN permissions p ON p.name = 'alarm_feedback_rules:manage'
WHERE r.name = 'admin'
ON CONFLICT DO NOTHING;
