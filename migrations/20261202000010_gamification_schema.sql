-- Vasak Gamification - Initial Schema
-- Migration: 20261202000010_gamification_schema.sql

-- 1. Extend users table with gamification fields
ALTER TABLE users
    ADD COLUMN IF NOT EXISTS total_xp BIGINT NOT NULL DEFAULT 0,
    ADD COLUMN IF NOT EXISTS karma BIGINT NOT NULL DEFAULT 0,
    ADD COLUMN IF NOT EXISTS current_level INT NOT NULL DEFAULT 1,
    ADD COLUMN IF NOT EXISTS streak_days INT NOT NULL DEFAULT 0,
    ADD COLUMN IF NOT EXISTS last_activity_at TIMESTAMPTZ,
    ADD COLUMN IF NOT EXISTS last_login_at TIMESTAMPTZ;

CREATE INDEX IF NOT EXISTS idx_users_total_xp ON users(total_xp);
CREATE INDEX IF NOT EXISTS idx_users_current_level ON users(current_level);

-- 2. XP Transaction Ledger (immutable, append-only)
CREATE TABLE IF NOT EXISTS xp_transactions (
    id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    user_id UUID NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    amount BIGINT NOT NULL, -- positive or negative
    source_type TEXT NOT NULL CHECK (source_type IN ('activity', 'achievement', 'bonus_event', 'admin_grant')),
    activity_type TEXT CHECK (activity_type IN ('register', 'complete_profile', 'daily_login', 'create_thread', 'reply', 'receive_like', 'mark_solution', 'unlock_achievement')),
    reference_id UUID, -- post_id, thread_id, achievement_id, etc.
    reason TEXT NOT NULL,
    created_by UUID REFERENCES users(id), -- NULL = system, set = admin who granted
    multiplier_applied NUMERIC(4,2) NOT NULL DEFAULT 1.00,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE INDEX idx_xp_transactions_user_id ON xp_transactions(user_id);
CREATE INDEX idx_xp_transactions_created_at ON xp_transactions(created_at);
CREATE INDEX idx_xp_transactions_source_type ON xp_transactions(source_type);
CREATE INDEX idx_xp_transactions_created_by ON xp_transactions(created_by);

-- 3. Achievements definition
CREATE TABLE IF NOT EXISTS achievements (
    id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    slug TEXT NOT NULL UNIQUE,
    name TEXT NOT NULL,
    description TEXT NOT NULL,
    icon_url TEXT,
    is_secret BOOLEAN NOT NULL DEFAULT FALSE,
    trigger_type TEXT NOT NULL CHECK (trigger_type IN ('posts_count', 'threads_count', 'likes_received', 'days_registered', 'streak_days', 'total_xp', 'solutions_count', 'custom')),
    trigger_value BIGINT NOT NULL DEFAULT 1,
    tier_config JSONB NOT NULL DEFAULT '{"bronze": 1, "silver": 10, "gold": 100}',
    xp_reward BIGINT NOT NULL DEFAULT 50,
    sort_order INT NOT NULL DEFAULT 0,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE INDEX idx_achievements_slug ON achievements(slug);
CREATE INDEX idx_achievements_trigger_type ON achievements(trigger_type);

-- 4. User Achievement Progress (per tier)
CREATE TABLE IF NOT EXISTS user_achievements (
    user_id UUID NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    achievement_id UUID NOT NULL REFERENCES achievements(id) ON DELETE CASCADE,
    current_tier INT NOT NULL DEFAULT 0 CHECK (current_tier BETWEEN 0 AND 3), -- 0=none, 1=bronze, 2=silver, 3=gold
    progress BIGINT NOT NULL DEFAULT 0,
    bronze_unlocked_at TIMESTAMPTZ,
    silver_unlocked_at TIMESTAMPTZ,
    gold_unlocked_at TIMESTAMPTZ,
    updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    PRIMARY KEY (user_id, achievement_id)
);

CREATE INDEX idx_user_achievements_user_id ON user_achievements(user_id);
CREATE INDEX idx_user_achievements_current_tier ON user_achievements(current_tier);

-- 5. XP Modifiers (Global events, role-based, user-targeted)
CREATE TABLE IF NOT EXISTS xp_modifiers (
    id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    name TEXT NOT NULL,
    multiplier NUMERIC(4,2) NOT NULL CHECK (multiplier > 0 AND multiplier <= 10),
    target_type TEXT NOT NULL CHECK (target_type IN ('global', 'role', 'user')),
    target_id UUID, -- role_id or user_id when target_type != 'global'
    activity_types TEXT[] DEFAULT NULL, -- NULL = all activities
    starts_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    ends_at TIMESTAMPTZ, -- NULL = permanent
    is_consumable BOOLEAN NOT NULL DEFAULT FALSE, -- If true, users must activate it
    max_uses INT, -- For consumables: max activations per user
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

-- Partial index not possible with NOW() in predicate; use WHERE clause in queries instead
-- CREATE INDEX idx_xp_modifiers_active ON xp_modifiers(starts_at, ends_at) WHERE ends_at IS NULL OR ends_at > NOW();
CREATE INDEX idx_xp_modifiers_target ON xp_modifiers(target_type, target_id);

-- 6. User Boosters (activated consumables)
CREATE TABLE IF NOT EXISTS user_boosters (
    user_id UUID NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    modifier_id UUID NOT NULL REFERENCES xp_modifiers(id) ON DELETE CASCADE,
    activated_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    expires_at TIMESTAMPTZ NOT NULL,
    uses_remaining INT NOT NULL DEFAULT 1,
    PRIMARY KEY (user_id, modifier_id)
);

CREATE INDEX idx_user_boosters_expires ON user_boosters(expires_at);

-- 7. Gamification Ranks (visual ranks by level)
CREATE TABLE IF NOT EXISTS gamification_ranks (
    id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    name TEXT NOT NULL UNIQUE,
    min_level INT NOT NULL DEFAULT 1,
    max_level INT, -- NULL = no upper bound
    icon TEXT,
    color TEXT, -- Hex color
    sort_order INT NOT NULL DEFAULT 0,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE INDEX idx_gamification_ranks_level ON gamification_ranks(min_level);

-- 8. Special Ranks (manual awards, coexist with gamification)
CREATE TABLE IF NOT EXISTS special_ranks (
    id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    name TEXT NOT NULL UNIQUE,
    description TEXT,
    icon TEXT,
    color TEXT,
    sort_order INT NOT NULL DEFAULT 0,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

-- 9. User Special Ranks (many-to-many)
CREATE TABLE IF NOT EXISTS user_special_ranks (
    user_id UUID NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    special_rank_id UUID NOT NULL REFERENCES special_ranks(id) ON DELETE CASCADE,
    granted_by UUID NOT NULL REFERENCES users(id),
    granted_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    PRIMARY KEY (user_id, special_rank_id)
);

CREATE INDEX idx_user_special_ranks_user_id ON user_special_ranks(user_id);

-- 10. Updated_at triggers
CREATE OR REPLACE FUNCTION update_updated_at_column()
RETURNS TRIGGER AS $$
BEGIN
    NEW.updated_at = NOW();
    RETURN NEW;
END;
$$ LANGUAGE plpgsql;

DROP TRIGGER IF EXISTS update_achievements_updated_at ON achievements;
CREATE TRIGGER update_achievements_updated_at
    BEFORE UPDATE ON achievements
    FOR EACH ROW EXECUTE FUNCTION update_updated_at_column();

DROP TRIGGER IF EXISTS update_xp_modifiers_updated_at ON xp_modifiers;
CREATE TRIGGER update_xp_modifiers_updated_at
    BEFORE UPDATE ON xp_modifiers
    FOR EACH ROW EXECUTE FUNCTION update_updated_at_column();

DROP TRIGGER IF EXISTS update_gamification_ranks_updated_at ON gamification_ranks;
CREATE TRIGGER update_gamification_ranks_updated_at
    BEFORE UPDATE ON gamification_ranks
    FOR EACH ROW EXECUTE FUNCTION update_updated_at_column();

DROP TRIGGER IF EXISTS update_special_ranks_updated_at ON special_ranks;
CREATE TRIGGER update_special_ranks_updated_at
    BEFORE UPDATE ON special_ranks
    FOR EACH ROW EXECUTE FUNCTION update_updated_at_column();

-- 11. Default Gamification Ranks (Steam-style progression)
INSERT INTO gamification_ranks (name, min_level, max_level, icon, color, sort_order) VALUES
    ('Novato', 1, 9, 'user', '#9ca3af', 1),
    ('Aprendiz', 10, 19, 'graduation-cap', '#3b82f6', 2),
    ('Participante', 20, 39, 'message-square', '#22c55e', 3),
    ('Colaborador', 40, 59, 'users', '#f59e0b', 4),
    ('Experto', 60, 79, 'star', '#ef4444', 5),
    ('Maestro', 80, 99, 'award', '#8b5cf6', 6),
    ('Leyenda', 100, NULL, 'crown', '#ec4899', 7)
ON CONFLICT (name) DO NOTHING;

-- 12. Default Achievements
INSERT INTO achievements (slug, name, description, icon_url, trigger_type, trigger_value, tier_config, xp_reward, sort_order, is_secret) VALUES
    ('first-post', 'Primer Paso', 'Publica tu primer mensaje en el foro', 'message-square', 'posts_count', 1, '{"bronze": 1, "silver": 10, "gold": 100}', 50, 1, FALSE),
    ('thread-starter', 'Iniciador', 'Crea tu primer hilo', 'plus-circle', 'threads_count', 1, '{"bronze": 1, "silver": 5, "gold": 25}', 50, 2, FALSE),
    ('helpful-member', 'Servicial', 'Recibe votos útiles en tus respuestas', 'heart', 'likes_received', 10, '{"bronze": 10, "silver": 50, "gold": 200}', 100, 3, FALSE),
    ('problem-solver', 'Solucionador', 'Tus respuestas son marcadas como solución', 'check-circle', 'solutions_count', 1, '{"bronze": 1, "silver": 5, "gold": 20}', 150, 4, FALSE),
    ('loyal-member', 'Fiel Seguidor', 'Un año registrado en el foro', 'calendar', 'days_registered', 365, '{"bronze": 365, "silver": 730, "gold": 1095}', 200, 5, FALSE),
    ('streak-master', 'Racha Imparable', 'Mantén una racha de inicio de sesión diario', 'flame', 'streak_days', 7, '{"bronze": 7, "silver": 30, "gold": 100}', 100, 6, FALSE),
    ('level-10', 'Subiendo de Nivel', 'Alcanza el nivel 10', 'trending-up', 'total_xp', 0, '{"bronze": 10}', 0, 7, TRUE), -- Secret: unlocks at level 10
    ('level-50', 'Mitad del Camino', 'Alcanza el nivel 50', 'mountain', 'total_xp', 0, '{"bronze": 50}', 0, 8, TRUE),
    ('level-100', 'Centuria', 'Alcanza el nivel 100', 'zap', 'total_xp', 0, '{"bronze": 100}', 0, 9, TRUE)
ON CONFLICT (slug) DO NOTHING;

-- 13. Default Special Ranks
INSERT INTO special_ranks (name, description, icon, color, sort_order) VALUES
    ('Fundador', 'Miembro fundador de la comunidad', 'gem', '#f59e0b', 1),
    ('Traductor', 'Contribuyó traduciendo la interfaz', 'globe', '#3b82f6', 2),
    ('Diseñador', 'Ganador del concurso de diseño', 'palette', '#ec4899', 3),
    ('Moderador Veterano', 'Años de servicio como moderador', 'shield', '#ef4444', 4),
    ('Embajador', 'Representó a la comunidad en eventos', 'flag', '#22c55e', 5)
ON CONFLICT (name) DO NOTHING;
