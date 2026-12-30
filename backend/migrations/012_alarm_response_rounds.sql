-- Alarm response rounds (Rückmeldung).
-- A follow-up mail that updates an alarm starts a new round when a backup rule matches, so an
-- alarm can now have several rounds. Adds alarm_response_rounds (one row per request, with its
-- reason), alarms.backup_round_id (the current round; backup_requested_at / backup_group_id /
-- backup_reason / backup_rule_id stay a snapshot of it) and keys alarm_responses by round
-- instead of by alarm. Existing requests are backfilled as one round each.

-- The FK definitions and the primary-key swap lock alarms and alarm_responses; give up instead
-- of queueing behind a long transaction (the file is idempotent and can be re-run).
SET lock_timeout = '5s';

CREATE TABLE IF NOT EXISTS alarm_response_rounds (
    id UUID PRIMARY KEY DEFAULT uuid_generate_v4(),
    alarm_id UUID NOT NULL REFERENCES alarms(id) ON DELETE CASCADE,
    started_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    backup_group_id UUID REFERENCES groups(id) ON DELETE SET NULL,
    reason VARCHAR(20) NOT NULL CHECK (reason IN ('shift_status', 'keyword_rule')),
    rule_id UUID REFERENCES alarm_feedback_rules(id) ON DELETE SET NULL,
    from_follow_up BOOLEAN NOT NULL DEFAULT false
);

CREATE INDEX IF NOT EXISTS idx_alarm_response_rounds_alarm_id
    ON alarm_response_rounds (alarm_id, started_at DESC);

ALTER TABLE alarms ADD COLUMN IF NOT EXISTS backup_round_id UUID
    REFERENCES alarm_response_rounds(id) ON DELETE SET NULL;

-- Backfill: every existing request becomes the alarm's first (and current) round.
INSERT INTO alarm_response_rounds (alarm_id, started_at, backup_group_id, reason, rule_id)
SELECT a.id, a.backup_requested_at, a.backup_group_id,
       COALESCE(a.backup_reason, 'shift_status'), a.backup_rule_id
FROM alarms a
WHERE a.backup_requested_at IS NOT NULL
  AND a.backup_round_id IS NULL
  AND NOT EXISTS (SELECT 1 FROM alarm_response_rounds r WHERE r.alarm_id = a.id);

UPDATE alarms a SET backup_round_id = r.id
FROM alarm_response_rounds r
WHERE r.alarm_id = a.id AND a.backup_round_id IS NULL;

-- Answers belong to a round. Rows of alarms without a round cannot exist (an answer requires a
-- request), but are dropped defensively so the column can become NOT NULL.
ALTER TABLE alarm_responses ADD COLUMN IF NOT EXISTS round_id UUID
    REFERENCES alarm_response_rounds(id) ON DELETE CASCADE;

UPDATE alarm_responses r SET round_id = a.backup_round_id
FROM alarms a
WHERE a.id = r.alarm_id AND r.round_id IS NULL;

DELETE FROM alarm_responses WHERE round_id IS NULL;

ALTER TABLE alarm_responses ALTER COLUMN round_id SET NOT NULL;

DO $$
BEGIN
    IF EXISTS (
        SELECT 1 FROM pg_constraint
        WHERE conname = 'alarm_responses_pkey'
          AND conrelid = 'alarm_responses'::regclass
          AND pg_get_constraintdef(oid) = 'PRIMARY KEY (alarm_id, user_id)'
    ) THEN
        ALTER TABLE alarm_responses DROP CONSTRAINT alarm_responses_pkey;
        ALTER TABLE alarm_responses ADD CONSTRAINT alarm_responses_pkey PRIMARY KEY (round_id, user_id);
    END IF;
END $$;

CREATE INDEX IF NOT EXISTS idx_alarm_responses_alarm_id ON alarm_responses (alarm_id);
