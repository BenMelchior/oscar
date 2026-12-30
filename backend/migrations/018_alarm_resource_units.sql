-- Add alarm_resource_units(): the uppercased unit names in an alarm's resource_called list.
-- A follow-up mail for another vehicle appends it ("A, B"), so unit matches test membership
-- instead of equality. SQL mirror of resource_called_candidates in services/alarm.rs.
-- resource_called widens to TEXT: an appended list can outgrow VARCHAR(256), which would fail
-- every later follow-up update for that incident.
ALTER TABLE alarms ALTER COLUMN resource_called TYPE TEXT;

CREATE OR REPLACE FUNCTION alarm_resource_units(resource_called TEXT) RETURNS TEXT[]
LANGUAGE sql IMMUTABLE PARALLEL SAFE AS $$
    SELECT COALESCE(array_agg(DISTINCT upper(btrim(part))), '{}')
    FROM regexp_split_to_table(COALESCE(resource_called, ''), '[,;]') AS part
    WHERE btrim(part) <> ''
$$;
