-- Kiosk tokens expire. Existing tokens get a year from now; new and rotated ones get
-- KIOSK_TOKEN_VALIDITY_DAYS (default 365, 0 = never). NULL means the token never expires.
ALTER TABLE kiosk_displays ADD COLUMN IF NOT EXISTS token_expires_at TIMESTAMPTZ;
UPDATE kiosk_displays SET token_expires_at = NOW() + INTERVAL '365 days' WHERE token_expires_at IS NULL;
