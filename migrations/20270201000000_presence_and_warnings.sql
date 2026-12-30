-- Presence (online status) and warning-system columns on users.
-- These back the moderation warning levels and the WebSocket online-status feature.
ALTER TABLE users
    ADD COLUMN IF NOT EXISTS warning_level TEXT NOT NULL DEFAULT 'active',
    ADD COLUMN IF NOT EXISTS warning_count INT NOT NULL DEFAULT 0,
    ADD COLUMN IF NOT EXISTS is_online BOOLEAN NOT NULL DEFAULT FALSE,
    ADD COLUMN IF NOT EXISTS last_seen_at TIMESTAMPTZ,
    ADD COLUMN IF NOT EXISTS streak_frozen BOOLEAN NOT NULL DEFAULT FALSE;

CREATE INDEX IF NOT EXISTS idx_users_is_online ON users(is_online) WHERE is_online = TRUE;
