-- Passwordless auth: magic-link / code tokens, refresh tokens, the JWT denylist and
-- per-email login throttling.

-- Magic-link token and 6-digit code. token_hash is Argon2; token_lookup is the SHA-256 hex of
-- the plaintext so verification finds the row in O(1) before the single Argon2 compare.
CREATE TABLE auth_tokens (
    id UUID PRIMARY KEY DEFAULT uuid_generate_v4(),
    user_id UUID NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    token_hash VARCHAR(255) NOT NULL,
    token_lookup VARCHAR(64),
    token_type VARCHAR(20) NOT NULL,
    expires_at TIMESTAMPTZ NOT NULL,
    used_at TIMESTAMPTZ,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE INDEX idx_auth_tokens_user_id ON auth_tokens(user_id);
CREATE INDEX idx_auth_tokens_expires_at ON auth_tokens(expires_at);
CREATE INDEX idx_auth_tokens_lookup_active
    ON auth_tokens (token_lookup, token_type)
    WHERE token_lookup IS NOT NULL AND used_at IS NULL;

CREATE TABLE refresh_tokens (
    id UUID PRIMARY KEY DEFAULT uuid_generate_v4(),
    user_id UUID NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    token_hash TEXT NOT NULL,
    expires_at TIMESTAMPTZ NOT NULL,
    used_at TIMESTAMPTZ,
    revoked_at TIMESTAMPTZ,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE INDEX idx_refresh_tokens_hash ON refresh_tokens(token_hash);
CREATE INDEX idx_refresh_tokens_user_id ON refresh_tokens(user_id);
CREATE INDEX idx_refresh_tokens_expires_at ON refresh_tokens(expires_at);

-- JWT denylist: access tokens are stateless, so logout records the token's jti here and the
-- auth middleware rejects it. Rows are only needed until the token would have expired anyway.
CREATE TABLE revoked_jwts (
    jti UUID PRIMARY KEY,
    user_id UUID NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    expires_at TIMESTAMPTZ NOT NULL,
    revoked_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE INDEX idx_revoked_jwts_expires_at ON revoked_jwts (expires_at);

-- Per-email login throttling, keyed by lowercased email whether or not an account exists so
-- throttle responses leak nothing about which addresses are registered.
--   * login_emails_sent / login_window_started_at: magic-link emails per address per window.
--   * failed_verify_attempts / first_failed_at / verify_locked_until: code verification lockout.
CREATE TABLE auth_rate_limits (
    email_lower TEXT PRIMARY KEY,
    login_emails_sent INT NOT NULL DEFAULT 0,
    login_window_started_at TIMESTAMPTZ,
    failed_verify_attempts INT NOT NULL DEFAULT 0,
    first_failed_at TIMESTAMPTZ,
    verify_locked_until TIMESTAMPTZ,
    updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);
