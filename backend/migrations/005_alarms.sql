-- Alarms ingested from alarm mail, and per-unit intervention notification subscriptions.
-- Sensitive fields are nulled by the daily cleanup task after 24h.

CREATE TABLE alarms (
    id UUID PRIMARY KEY DEFAULT uuid_generate_v4(),
    alarm_message_id TEXT NOT NULL UNIQUE,
    incident_number VARCHAR(64) NOT NULL,
    alarm_datetime TIMESTAMPTZ,
    keyword VARCHAR(256),
    resource_called VARCHAR(256),
    description TEXT,
    target_street VARCHAR(256),
    target_segment VARCHAR(256),
    target_locality VARCHAR(256),
    target_municipality VARCHAR(256),
    target_region VARCHAR(256),
    target_object VARCHAR(256),
    target_object_type VARCHAR(64),
    longitude DOUBLE PRECISION,
    latitude DOUBLE PRECISION,
    -- Last server-side geocoding attempt. Resolved coordinates are written to latitude/longitude;
    -- this stamps failed lookups so they are not retried until GEOCODING_RETRY_AFTER_HOURS.
    geocode_attempted_at TIMESTAMPTZ,
    transport_street VARCHAR(256),
    transport_locality VARCHAR(256),
    transport_city VARCHAR(256),
    patient_last_name VARCHAR(256),
    patient_first_name VARCHAR(256),
    patient_gender VARCHAR(16),
    patient_age INTEGER,
    resources JSONB,
    -- Roster shift that was called; drives alarms:see_own visibility and notifications.
    roster_id UUID REFERENCES roster_shifts(id) ON DELETE SET NULL,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE INDEX idx_alarms_created_at ON alarms(created_at DESC);
CREATE INDEX idx_alarms_incident_number ON alarms(incident_number);
CREATE INDEX idx_alarms_roster_id ON alarms(roster_id);
CREATE INDEX idx_alarms_geocode_pending
    ON alarms (geocode_attempted_at)
    WHERE latitude IS NULL OR longitude IS NULL;

-- Chefs de section subscribe to interventions of specific units (push, frontend, mail).
CREATE TABLE user_intervention_notification_subscriptions (
    id UUID PRIMARY KEY DEFAULT uuid_generate_v4(),
    user_id UUID NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    unit_id UUID NOT NULL REFERENCES units(id) ON DELETE CASCADE,
    push_enabled BOOLEAN NOT NULL DEFAULT false,
    frontend_enabled BOOLEAN NOT NULL DEFAULT false,
    mail_enabled BOOLEAN NOT NULL DEFAULT false,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    UNIQUE (user_id, unit_id)
);

CREATE INDEX idx_user_intervention_notification_subscriptions_unit_id
    ON user_intervention_notification_subscriptions(unit_id);
CREATE INDEX idx_user_intervention_notification_subscriptions_user_id
    ON user_intervention_notification_subscriptions(user_id);
