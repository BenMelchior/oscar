-- Response rounds over several groups. An alarm calls several vehicles and each one whose shift
-- requests backup (status, keyword rule, manual vehicle) brings its own backup group, so a round
-- now asks every one of them at once. Adds alarm_response_round_groups (one row per triggering
-- unit and its group); eligibility, answers and listing go through it via alarms.backup_round_id.
-- alarm_response_rounds.backup_group_id and alarms.backup_group_id / backup_reason /
-- backup_rule_id stay a snapshot of the round's first group. Existing rounds are backfilled
-- with their single group.

CREATE TABLE IF NOT EXISTS alarm_response_round_groups (
    id UUID PRIMARY KEY DEFAULT uuid_generate_v4(),
    round_id UUID NOT NULL REFERENCES alarm_response_rounds(id) ON DELETE CASCADE,
    group_id UUID NOT NULL REFERENCES groups(id) ON DELETE CASCADE,
    -- The vehicle that requested this group. NULL for backfilled rounds whose unit is unknown.
    unit_id UUID REFERENCES units(id) ON DELETE SET NULL,
    reason VARCHAR(20) NOT NULL
        CHECK (reason IN ('shift_status', 'keyword_rule', 'manual_vehicle')),
    rule_id UUID REFERENCES alarm_feedback_rules(id) ON DELETE SET NULL,
    -- Shift status at the moment the round started; NULL for a manual vehicle.
    shift_status VARCHAR(50),
    position SMALLINT NOT NULL DEFAULT 0
);

CREATE INDEX IF NOT EXISTS idx_alarm_response_round_groups_round_id
    ON alarm_response_round_groups (round_id, position);
CREATE INDEX IF NOT EXISTS idx_alarm_response_round_groups_group_id
    ON alarm_response_round_groups (group_id);

-- Backfill: every existing round asked exactly its snapshotted group. The unit is the alarm's
-- linked shift for a status / keyword round and unknown otherwise.
INSERT INTO alarm_response_round_groups (round_id, group_id, unit_id, reason, rule_id)
SELECT r.id, r.backup_group_id,
       CASE WHEN r.reason <> 'manual_vehicle' THEN rs.unit_id END,
       r.reason, r.rule_id
FROM alarm_response_rounds r
JOIN alarms a ON a.id = r.alarm_id
LEFT JOIN roster_shifts rs ON rs.id = a.roster_id
WHERE r.backup_group_id IS NOT NULL
  AND NOT EXISTS (SELECT 1 FROM alarm_response_round_groups g WHERE g.round_id = r.id);
