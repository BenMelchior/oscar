-- Manual vehicles: cars that never appear in the roster export can be created by hand as
-- `units` rows (units.source = 'manual') so their interventions show up in the per-unit
-- statistics. A manual vehicle's backup group is pushed on every new alarm for it, recorded as
-- backup reason 'manual_vehicle' (alarms.backup_reason, alarm_response_rounds.reason). Adds the
-- vehicles:read / vehicles:manage permissions and grants both to admin.

SET lock_timeout = '5s';

ALTER TABLE units ADD COLUMN IF NOT EXISTS source VARCHAR(10) NOT NULL DEFAULT 'roster'
    CHECK (source IN ('roster', 'manual'));

-- Both CHECKs were created inline (011, 012), so Postgres named them <table>_<column>_check.
-- Drop and re-add in one statement: the apply script runs in autocommit, and a lock timeout
-- between two statements would leave the column unchecked.
ALTER TABLE alarms
    DROP CONSTRAINT IF EXISTS alarms_backup_reason_check,
    ADD CONSTRAINT alarms_backup_reason_check
        CHECK (backup_reason IN ('shift_status', 'keyword_rule', 'manual_vehicle'));

ALTER TABLE alarm_response_rounds
    DROP CONSTRAINT IF EXISTS alarm_response_rounds_reason_check,
    ADD CONSTRAINT alarm_response_rounds_reason_check
        CHECK (reason IN ('shift_status', 'keyword_rule', 'manual_vehicle'));

-- Permissions -----------------------------------------------------------------------------

INSERT INTO permissions (name, description) VALUES
    ('vehicles:read', 'Fahrzeuge (Roster-Export und manuell angelegte) ansehen'),
    ('vehicles:manage', 'Manuelle Fahrzeuge anlegen, bearbeiten und löschen')
ON CONFLICT (name) DO NOTHING;

INSERT INTO role_permissions (role_id, permission_id)
SELECT r.id, p.id
FROM roles r
JOIN (VALUES
    ('admin', 'vehicles:read'),
    ('admin', 'vehicles:manage')
) AS grants(role_name, permission_name) ON grants.role_name = r.name
JOIN permissions p ON p.name = grants.permission_name
ON CONFLICT DO NOTHING;
