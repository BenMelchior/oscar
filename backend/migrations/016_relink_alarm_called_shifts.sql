-- Re-link alarms whose called shift was deleted by a roster re-import. The import replaces a
-- unit's shifts from today on, and alarms.roster_id is ON DELETE SET NULL, so the link was lost
-- (the import now re-links in the same transaction). Same rule as the ingest lookup: a shift of
-- a unit named in resource_called that covers the alarm time, latest start first.
UPDATE alarms a
SET roster_id = (
    SELECT rs.id
    FROM roster_shifts rs
    JOIN units u ON u.id = rs.unit_id
    WHERE rs.start_at <= COALESCE(a.alarm_datetime, a.created_at)
      AND rs.end_at >= COALESCE(a.alarm_datetime, a.created_at)
      AND upper(u.name) IN (
          SELECT upper(btrim(c, E' \t\r\n'))
          FROM regexp_split_to_table(a.resource_called, '[,;]') AS c
      )
    ORDER BY rs.start_at DESC
    LIMIT 1
)
WHERE a.roster_id IS NULL
  AND a.resource_called IS NOT NULL;
