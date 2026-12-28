-- Admin settings table
-- Stores configurable settings for the forum administration
-- Used by admin UI at /admin/settings (GET /api/admin/settings, PUT /api/admin/settings)

-- Table for admin-editable settings
CREATE TABLE admin_settings (
    key VARCHAR(100) PRIMARY KEY,
    value TEXT NOT NULL,
    description TEXT,
    updated_at TIMESTAMP WITH TIME ZONE DEFAULT NOW(),
    updated_by UUID REFERENCES users(id)
);

-- Insert default development settings
INSERT INTO admin_settings (key, value, description) VALUES
-- Site identity
('site_name', 'VasakOS Forum', 'Nombre del sitio'),
('site_description', 'Comparte conocimiento, resuelve dudas y colabora con otros usuarios.', 'Descripción del sitio'),

-- Karma/XP configuration
('karma_formula', 'post_upvote * 5 + post_downvote * -2 + reply_upvote * 3', 'Fórmula de cálculo de karma'),
('xp_multiplier', '1', 'Multiplicador de XP por acción'),

-- Warning/Mute/Ban thresholds
('warning_thresholds', '{"0": "warning", "1": "muted", "2": "ban"}', 'Umbrales de advertencia/muted/ban por nivel de advertencias'),

-- Promotion rules
('promotion_rules', '{"min_xp": 100, "rank": "Collaborator"}, {"min_xp": 500, "rank": "Contributor"}, {"min_xp": 2000, "rank": "Veteran"}', 'Reglas de promoción automática por XP'),

-- Reputation display
('reputation_display', '{"show_badges": true, "show_rank": true}', 'Qué mostrar en perfiles de reputación'),

-- Feature flags
('enabled_features', '{"search": true, "groups": true, "polls": true, "reactions": true, "read_receipts": true, "warnings": true, "moderation": true, "resources": true, "gamification": true, "pm": true}', 'Bandera de features activados'),

-- Default metadata
('created_at', 'NOW()', 'Fecha de creación'),
('updated_at', 'NOW()', 'Fecha de última actualización');
