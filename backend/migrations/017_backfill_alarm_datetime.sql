-- Backfill alarms stored without an alarm time. A Druckdatum in the fall-back hour (ambiguous
-- local time) used to parse to NULL, which sorted the alarm behind every dated one, hid it from
-- the kiosk and kept it out of the PII cleanup. Ingest now always sets the time; created_at is
-- within seconds of the real alarm time.
UPDATE alarms SET alarm_datetime = created_at WHERE alarm_datetime IS NULL;
