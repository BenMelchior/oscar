-- Alarm detail retention. An alarm keeps its details (patient, street, coordinates, description,
-- object, transport destination, region) only until alarms.details_expire_at, which ingest sets
-- to three hours after the alarm mail and every follow-up mail pushes out again. The cleanup
-- task then nulls them and clears the column; NULL means "already scrubbed". What stays for
-- statistics: incident number, time, keyword, locality, municipality, called vehicles, the
-- called shift and the responses.
-- Existing alarms are scrubbed here under the same rule, and the search terms that
-- alarms:search wrote to the audit log (a searched patient name outlived the cleanup) are removed.

ALTER TABLE alarms ADD COLUMN IF NOT EXISTS details_expire_at TIMESTAMPTZ;

-- Alarms younger than three hours run out on schedule.
UPDATE alarms
SET details_expire_at = created_at + INTERVAL '3 hours'
WHERE details_expire_at IS NULL
  AND created_at > NOW() - INTERVAL '3 hours';

UPDATE alarms
SET description = NULL,
    target_street = NULL,
    target_segment = NULL,
    target_region = NULL,
    target_object = NULL,
    target_object_type = NULL,
    longitude = NULL,
    latitude = NULL,
    geocode_attempted_at = NULL,
    transport_street = NULL,
    transport_locality = NULL,
    transport_city = NULL,
    patient_last_name = NULL,
    patient_first_name = NULL,
    patient_gender = NULL,
    patient_age = NULL,
    updated_at = NOW()
WHERE details_expire_at IS NULL;

CREATE INDEX IF NOT EXISTS idx_alarms_details_expire_at
    ON alarms (details_expire_at)
    WHERE details_expire_at IS NOT NULL;

UPDATE audit_logs
SET details = details - 'query'
WHERE action = 'alarms:search' AND details ? 'query';
