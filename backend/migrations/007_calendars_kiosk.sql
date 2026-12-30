-- Calendars and kiosk displays.
-- A calendar is either internal (kind = 'internal': events live on the CalDAV server at
-- caldav_path, relative to CALDAV_URL) or an external iCal subscription (kind = 'ical': fetched
-- from url and cached in kiosk_ical_feed_cache). Postgres only holds metadata and which groups
-- may read or write a calendar.

CREATE TABLE calendars (
    id UUID PRIMARY KEY DEFAULT uuid_generate_v4(),
    kind TEXT NOT NULL,
    name TEXT NOT NULL,
    description TEXT,
    color VARCHAR(7) NOT NULL DEFAULT '#3b82f6',
    icon TEXT NOT NULL DEFAULT 'calendar',
    caldav_path TEXT UNIQUE,
    url TEXT,
    created_by UUID REFERENCES users(id) ON DELETE SET NULL,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    CONSTRAINT calendars_kind_check CHECK (kind IN ('internal', 'ical')),
    CONSTRAINT calendars_kind_fields_check CHECK (
           (kind = 'internal' AND caldav_path IS NOT NULL AND url IS NULL)
        OR (kind = 'ical' AND url IS NOT NULL AND caldav_path IS NULL)
    )
);

-- Access attaches to groups only (never to users), mirroring the RBAC model.
CREATE TABLE calendar_group_access (
    calendar_id UUID NOT NULL REFERENCES calendars(id) ON DELETE CASCADE,
    group_id UUID NOT NULL REFERENCES groups(id) ON DELETE CASCADE,
    access_level VARCHAR(10) NOT NULL CHECK (access_level IN ('read', 'write')),
    granted_by UUID REFERENCES users(id) ON DELETE SET NULL,
    granted_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    PRIMARY KEY (calendar_id, group_id)
);

CREATE INDEX idx_calendar_group_access_group ON calendar_group_access(group_id);

-- Fetched iCal feeds. events holds the parsed kiosk horizon; raw_ics keeps the full body so
-- the calendar page can expand any window.
CREATE TABLE kiosk_ical_feed_cache (
    feed_id UUID PRIMARY KEY REFERENCES calendars(id) ON DELETE CASCADE,
    events JSONB NOT NULL DEFAULT '[]'::jsonb,
    raw_ics TEXT,
    fetched_at TIMESTAMPTZ,
    last_error TEXT,
    last_error_at TIMESTAMPTZ
);

-- Token-gated public roster boards.
CREATE TABLE kiosk_displays (
    id UUID PRIMARY KEY DEFAULT uuid_generate_v4(),
    name TEXT NOT NULL,
    token_hash TEXT NOT NULL UNIQUE,
    unit_ids UUID[] NOT NULL CHECK (cardinality(unit_ids) >= 1),
    settings JSONB NOT NULL DEFAULT '{}'::jsonb,
    created_by UUID REFERENCES users(id) ON DELETE SET NULL,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    last_used_at TIMESTAMPTZ
);

CREATE INDEX idx_kiosk_displays_token_hash ON kiosk_displays(token_hash);

-- Calendars shown on a kiosk display.
CREATE TABLE kiosk_display_ical_feeds (
    display_id UUID NOT NULL REFERENCES kiosk_displays(id) ON DELETE CASCADE,
    feed_id UUID NOT NULL REFERENCES calendars(id) ON DELETE CASCADE,
    refresh_interval_seconds INT NOT NULL DEFAULT 300 CHECK (refresh_interval_seconds >= 60 AND refresh_interval_seconds <= 3600),
    sort_order INT NOT NULL DEFAULT 0,
    PRIMARY KEY (display_id, feed_id)
);

CREATE INDEX idx_kiosk_display_ical_feeds_feed ON kiosk_display_ical_feeds(feed_id);
