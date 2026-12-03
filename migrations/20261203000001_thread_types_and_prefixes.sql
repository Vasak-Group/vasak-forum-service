-- Phase 1: Thread Types and Prefixes
-- Migration: 20261203000001_thread_types_and_prefixes.sql

-- 1. Thread type enum
CREATE TYPE thread_type AS ENUM ('discussion', 'question', 'poll', 'article');

-- 2. Add thread_type and poll fields to threads
ALTER TABLE threads
    ADD COLUMN IF NOT EXISTS thread_type thread_type NOT NULL DEFAULT 'discussion',
    ADD COLUMN IF NOT EXISTS solution_post_id UUID REFERENCES posts(id) ON DELETE SET NULL,
    ADD COLUMN IF NOT EXISTS poll_options JSONB,
    ADD COLUMN IF NOT EXISTS poll_closes_at TIMESTAMPTZ,
    ADD COLUMN IF NOT EXISTS poll_public_votes BOOLEAN NOT NULL DEFAULT FALSE;

-- Index for thread_type filtering
CREATE INDEX IF NOT EXISTS idx_threads_thread_type ON threads(thread_type);

-- 3. Thread prefixes table
CREATE TABLE IF NOT EXISTS thread_prefixes (
    id UUID PRIMARY KEY DEFAULT uuid_generate_v4(),
    category_id UUID NOT NULL REFERENCES categories(id) ON DELETE CASCADE,
    name VARCHAR(30) NOT NULL,
    slug VARCHAR(30) NOT NULL,
    color VARCHAR(7) NOT NULL DEFAULT '#6366F1',
    is_required BOOLEAN NOT NULL DEFAULT FALSE,
    sort_order INTEGER NOT NULL DEFAULT 0,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    UNIQUE(category_id, slug)
);

CREATE INDEX IF NOT EXISTS idx_thread_prefixes_category_id ON thread_prefixes(category_id);

-- 4. Add prefix_id to threads
ALTER TABLE threads
    ADD COLUMN IF NOT EXISTS prefix_id UUID REFERENCES thread_prefixes(id) ON DELETE SET NULL;

CREATE INDEX IF NOT EXISTS idx_threads_prefix_id ON threads(prefix_id);

-- 5. Post votes table (for question type up/down votes)
CREATE TABLE IF NOT EXISTS post_votes (
    id UUID PRIMARY KEY DEFAULT uuid_generate_v4(),
    post_id UUID NOT NULL REFERENCES posts(id) ON DELETE CASCADE,
    user_id UUID NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    vote_type VARCHAR(10) NOT NULL CHECK (vote_type IN ('up', 'down')),
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    UNIQUE(post_id, user_id)
);

CREATE INDEX IF NOT EXISTS idx_post_votes_post_id ON post_votes(post_id);
CREATE INDEX IF NOT EXISTS idx_post_votes_user_id ON post_votes(user_id);

-- 6. Add vote counts to posts for quick access
ALTER TABLE posts
    ADD COLUMN IF NOT EXISTS up_votes INTEGER NOT NULL DEFAULT 0,
    ADD COLUMN IF NOT EXISTS down_votes INTEGER NOT NULL DEFAULT 0;

-- 7. Updated_at trigger for thread_prefixes
CREATE OR REPLACE FUNCTION update_updated_at_column()
RETURNS TRIGGER AS $$
BEGIN
    NEW.updated_at = NOW();
    RETURN NEW;
END;
$$ LANGUAGE plpgsql;

DROP TRIGGER IF EXISTS update_thread_prefixes_updated_at ON thread_prefixes;
CREATE TRIGGER update_thread_prefixes_updated_at
    BEFORE UPDATE ON thread_prefixes
    FOR EACH ROW EXECUTE FUNCTION update_updated_at_column();

-- 8. Default prefixes for existing categories (optional seed)
INSERT INTO thread_prefixes (category_id, name, slug, color, sort_order)
SELECT c.id, 'Pregunta', 'pregunta', '#3B82F6', 1
FROM categories c
WHERE c.slug = 'help-support'
ON CONFLICT (category_id, slug) DO NOTHING;

INSERT INTO thread_prefixes (category_id, name, slug, color, sort_order)
SELECT c.id, 'Tutorial', 'tutorial', '#10B981', 2
FROM categories c
WHERE c.slug = 'help-support'
ON CONFLICT (category_id, slug) DO NOTHING;

INSERT INTO thread_prefixes (category_id, name, slug, color, sort_order)
SELECT c.id, 'Debate', 'debate', '#8B5CF6', 3
FROM categories c
WHERE c.slug = 'general'
ON CONFLICT (category_id, slug) DO NOTHING;

INSERT INTO thread_prefixes (category_id, name, slug, color, sort_order)
SELECT c.id, 'Anuncio', 'anuncio', '#EF4444', 0
FROM categories c
WHERE c.slug = 'announcements'
ON CONFLICT (category_id, slug) DO NOTHING;

INSERT INTO thread_prefixes (category_id, name, slug, color, sort_order)
SELECT c.id, 'Importante', 'importante', '#F59E0B', 1
FROM categories c
WHERE c.slug = 'announcements'
ON CONFLICT (category_id, slug) DO NOTHING;

INSERT INTO thread_prefixes (category_id, name, slug, color, sort_order)
SELECT c.id, 'Bug', 'bug', '#EF4444', 4
FROM categories c
WHERE c.slug = 'development'
ON CONFLICT (category_id, slug) DO NOTHING;

INSERT INTO thread_prefixes (category_id, name, slug, color, sort_order)
SELECT c.id, 'Feature', 'feature', '#10B981', 5
FROM categories c
WHERE c.slug = 'development'
ON CONFLICT (category_id, slug) DO NOTHING;
