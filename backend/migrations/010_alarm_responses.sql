-- Alarm groups, backup requests and alarm responses (Rückmeldung).
-- Links units.optional_group / backup_group (names from the roster export) to real groups under
-- the system group "Alarmgruppen" (optional_group_id / backup_group_id), snapshots the backup
-- request on alarms (backup_requested_at / backup_group_id) and adds the alarm_responses table.
-- No new permissions: answering is gated by backup-group membership, listing by alarms:view_details.

-- The FK definitions briefly lock units, alarms, groups and users; give up instead of queueing
-- behind a long transaction (the file is idempotent and can be re-run).
SET lock_timeout = '5s';

ALTER TABLE units ADD COLUMN IF NOT EXISTS optional_group_id UUID REFERENCES groups(id) ON DELETE SET NULL;
ALTER TABLE units ADD COLUMN IF NOT EXISTS backup_group_id UUID REFERENCES groups(id) ON DELETE SET NULL;
CREATE INDEX IF NOT EXISTS idx_units_backup_group_id ON units(backup_group_id);

-- Root system group (partial unique index idx_groups_unique_name_root from 001).
INSERT INTO groups (parent_id, name, description, is_system)
VALUES (
    NULL,
    'Alarmgruppen',
    'Alarmgruppen aus dem Dienstplan-Export (optionalGroup / backupGroup)',
    true
)
ON CONFLICT (LOWER(name)) WHERE parent_id IS NULL DO NOTHING;

-- One child per distinct (trimmed, case-insensitive) group name already stored on units.
-- DISTINCT ON keeps one spelling per LOWER(name) so the statement never conflicts with itself.
INSERT INTO groups (parent_id, name, is_system)
SELECT p.id, n.name, false
FROM (
    SELECT DISTINCT ON (LOWER(TRIM(g))) TRIM(g) AS name
    FROM (
        SELECT backup_group AS g FROM units
        UNION ALL
        SELECT optional_group FROM units
    ) s
    WHERE g IS NOT NULL AND TRIM(g) <> ''
    ORDER BY LOWER(TRIM(g)), TRIM(g)
) n
CROSS JOIN (
    SELECT id FROM groups WHERE parent_id IS NULL AND LOWER(name) = 'alarmgruppen' LIMIT 1
) p
ON CONFLICT (parent_id, LOWER(name)) WHERE parent_id IS NOT NULL DO NOTHING;

UPDATE units u
SET backup_group_id = g.id
FROM groups g
JOIN groups p ON p.id = g.parent_id AND p.parent_id IS NULL AND LOWER(p.name) = 'alarmgruppen'
WHERE u.backup_group IS NOT NULL
  AND TRIM(u.backup_group) <> ''
  AND LOWER(g.name) = LOWER(TRIM(u.backup_group))
  AND u.backup_group_id IS DISTINCT FROM g.id;

UPDATE units u
SET optional_group_id = g.id
FROM groups g
JOIN groups p ON p.id = g.parent_id AND p.parent_id IS NULL AND LOWER(p.name) = 'alarmgruppen'
WHERE u.optional_group IS NOT NULL
  AND TRIM(u.optional_group) <> ''
  AND LOWER(g.name) = LOWER(TRIM(u.optional_group))
  AND u.optional_group_id IS DISTINCT FROM g.id;

-- Snapshot of the backup request taken when the alarm was ingested.
ALTER TABLE alarms ADD COLUMN IF NOT EXISTS backup_requested_at TIMESTAMPTZ;
ALTER TABLE alarms ADD COLUMN IF NOT EXISTS backup_group_id UUID REFERENCES groups(id) ON DELETE SET NULL;
-- pending_for joins user_groups on this column; partial because most alarms never request backup.
CREATE INDEX IF NOT EXISTS idx_alarms_backup_group_id ON alarms(backup_group_id) WHERE backup_group_id IS NOT NULL;

-- One answer per backup-group member and alarm; a repeated PUT replaces it.
CREATE TABLE IF NOT EXISTS alarm_responses (
    alarm_id UUID NOT NULL REFERENCES alarms(id) ON DELETE CASCADE,
    user_id UUID NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    answer VARCHAR(12) NOT NULL CHECK (answer IN ('coming', 'coming_later', 'not_coming')),
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    PRIMARY KEY (alarm_id, user_id)
);
CREATE INDEX IF NOT EXISTS idx_alarm_responses_user_id ON alarm_responses(user_id);
