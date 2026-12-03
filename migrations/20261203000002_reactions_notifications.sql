-- Phase 2: Reactions, Notifications, Mentions, Thread Watches
-- Migration: 20261203000002_reactions_notifications.sql

-- 1. Reaction types enum
CREATE TYPE reaction_type AS ENUM ('like', 'love', 'useful', 'funny', 'disagree');

-- 2. Post reactions table
CREATE TABLE IF NOT EXISTS post_reactions (
    id UUID PRIMARY KEY DEFAULT uuid_generate_v4(),
    post_id UUID NOT NULL REFERENCES posts(id) ON DELETE CASCADE,
    user_id UUID NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    reaction_type reaction_type NOT NULL,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    UNIQUE(post_id, user_id, reaction_type)
);

CREATE INDEX IF NOT EXISTS idx_post_reactions_post_id ON post_reactions(post_id);
CREATE INDEX IF NOT EXISTS idx_post_reactions_user_id ON post_reactions(user_id);

-- 3. Thread reactions table (for OP reactions)
CREATE TABLE IF NOT EXISTS thread_reactions (
    id UUID PRIMARY KEY DEFAULT uuid_generate_v4(),
    thread_id UUID NOT NULL REFERENCES threads(id) ON DELETE CASCADE,
    user_id UUID NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    reaction_type reaction_type NOT NULL,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    UNIQUE(thread_id, user_id, reaction_type)
);

CREATE INDEX IF NOT EXISTS idx_thread_reactions_thread_id ON thread_reactions(thread_id);
CREATE INDEX IF NOT EXISTS idx_thread_reactions_user_id ON thread_reactions(user_id);

-- 4. Notifications table
CREATE TABLE IF NOT EXISTS notifications (
    id UUID PRIMARY KEY DEFAULT uuid_generate_v4(),
    user_id UUID NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    type VARCHAR(50) NOT NULL, -- 'mention', 'reaction', 'reply', 'solution', 'achievement', 'reply_watched', 'quote'
    title VARCHAR(200) NOT NULL,
    message TEXT,
    data JSONB, -- { post_id, thread_id, reaction_type, actor_id, etc }
    read_at TIMESTAMPTZ,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE INDEX IF NOT EXISTS idx_notifications_user_id ON notifications(user_id);
CREATE INDEX IF NOT EXISTS idx_notifications_user_id_read_at ON notifications(user_id, read_at);
CREATE INDEX IF NOT EXISTS idx_notifications_created_at ON notifications(created_at);

-- 5. Thread watches (subscribe to thread activity)
CREATE TABLE IF NOT EXISTS thread_watches (
    id UUID PRIMARY KEY DEFAULT uuid_generate_v4(),
    thread_id UUID NOT NULL REFERENCES threads(id) ON DELETE CASCADE,
    user_id UUID NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    UNIQUE(thread_id, user_id)
);

CREATE INDEX IF NOT EXISTS idx_thread_watches_thread_id ON thread_watches(thread_id);
CREATE INDEX IF NOT EXISTS idx_thread_watches_user_id ON thread_watches(user_id);

-- 6. User watches (subscribe to user activity)
CREATE TABLE IF NOT EXISTS user_watches (
    id UUID PRIMARY KEY DEFAULT uuid_generate_v4(),
    watcher_id UUID NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    watched_id UUID NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    UNIQUE(watcher_id, watched_id)
);

CREATE INDEX IF NOT EXISTS idx_user_watches_watcher_id ON user_watches(watcher_id);
CREATE INDEX IF NOT EXISTS idx_user_watches_watched_id ON user_watches(watched_id);

-- 7. Updated_at triggers
CREATE OR REPLACE FUNCTION update_updated_at_column()
RETURNS TRIGGER AS $$
BEGIN
    NEW.updated_at = NOW();
    RETURN NEW;
END;
$$ LANGUAGE plpgsql;

-- 8. Gamification event types for reactions
-- Note: GamificationEvent enum in vasak-gamification crate needs ReactionReceived variant
-- This will be handled in the Rust code

-- 9. Default reaction type configs (could be in a config table, for now hardcoded in Rust)
-- XP weights: like=2, love=3, useful=5, funny=1, disagree=0

-- 10. Insert notification types for reference (optional config table)
CREATE TABLE IF NOT EXISTS notification_types (
    type VARCHAR(50) PRIMARY KEY,
    title_template TEXT NOT NULL,
    message_template TEXT,
    default_priority INTEGER DEFAULT 0
);

INSERT INTO notification_types (type, title_template, message_template, default_priority) VALUES
('mention', 'Nueva mención', '{actor} te mencionó en {context}', 10),
('reaction', 'Nueva reacción', '{actor} reaccionó con {reaction} a tu {content_type}', 5),
('reply', 'Nueva respuesta', '{actor} respondió en {thread_title}', 8),
('solution', 'Respuesta marcada como solución', '{actor} marcó tu respuesta como solución en {thread_title}', 10),
('achievement', 'Logro desbloqueado', '¡Desbloqueaste el logro "{achievement_name}"!', 15),
('reply_watched', 'Nueva respuesta en hilo seguido', '{actor} respondió en "{thread_title}"', 7),
('quote', 'Tu mensaje fue citado', '{actor} citó tu mensaje en {thread_title}', 7)
ON CONFLICT (type) DO NOTHING;
