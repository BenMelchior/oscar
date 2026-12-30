-- Follow-up alarm mails applied to an existing alarm, keyed by Message-Id.
-- A follow-up updates the alarm in place (its Message-Id never reaches alarms.alarm_message_id),
-- so without this a re-delivered follow-up (IMAP crash before marking read, archive replay) was
-- applied again and started another Rückmeldung round with a second push.

CREATE TABLE IF NOT EXISTS alarm_follow_up_mails (
    message_id TEXT PRIMARY KEY,
    alarm_id UUID NOT NULL REFERENCES alarms(id) ON DELETE CASCADE,
    applied_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE INDEX IF NOT EXISTS idx_alarm_follow_up_mails_alarm_id ON alarm_follow_up_mails (alarm_id);
