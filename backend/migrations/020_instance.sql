-- Instance identity: one row per Oscar backend with a UUID generated once at creation.
-- The mobile apps use it (`GET /api/public/instance`, `instanceId` on every push) to tell
-- several backends on one phone apart. Two databases never share an id.
CREATE TABLE IF NOT EXISTS instance (
    id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    single_row BOOLEAN NOT NULL DEFAULT TRUE UNIQUE CHECK (single_row),
    created_at TIMESTAMPTZ NOT NULL DEFAULT now()
);

INSERT INTO instance DEFAULT VALUES
ON CONFLICT (single_row) DO NOTHING;
