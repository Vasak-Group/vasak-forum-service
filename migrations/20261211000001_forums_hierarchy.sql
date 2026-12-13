-- Forums hierarchy: Categories → Forums → Threads → Posts
-- Migration: 20261211000001_forums_hierarchy.sql

-- 1. Create forums table
CREATE TABLE IF NOT EXISTS forums (
    id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    category_id UUID NOT NULL REFERENCES categories(id) ON DELETE CASCADE,
    name VARCHAR(100) NOT NULL,
    slug VARCHAR(100) NOT NULL,
    description TEXT,
    icon VARCHAR(50),
    color VARCHAR(7),
    sort_order INTEGER NOT NULL DEFAULT 0,
    thread_count BIGINT NOT NULL DEFAULT 0,
    post_count BIGINT NOT NULL DEFAULT 0,
    last_post_at TIMESTAMPTZ,
    last_post_id UUID,
    is_active BOOLEAN NOT NULL DEFAULT TRUE,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    UNIQUE(category_id, slug)
);

CREATE INDEX idx_forums_category_id ON forums(category_id);
CREATE INDEX idx_forums_is_active ON forums(is_active);
CREATE INDEX idx_forums_sort_order ON forums(sort_order);

-- 2. Add forum_id to threads table
ALTER TABLE threads
    ADD COLUMN IF NOT EXISTS forum_id UUID REFERENCES forums(id) ON DELETE CASCADE;

CREATE INDEX IF NOT EXISTS idx_threads_forum_id ON threads(forum_id);

-- 3. Trigger for updated_at on forums
DROP TRIGGER IF EXISTS update_forums_updated_at ON forums;
CREATE TRIGGER update_forums_updated_at
    BEFORE UPDATE ON forums
    FOR EACH ROW EXECUTE FUNCTION update_updated_at_column();

-- 4. Function to update forum stats
CREATE OR REPLACE FUNCTION update_forum_stats(p_forum_id UUID)
RETURNS VOID AS $$
BEGIN
    UPDATE forums SET
        thread_count = (SELECT COUNT(*) FROM threads WHERE forum_id = p_forum_id AND is_active = TRUE),
        post_count = (
            SELECT COUNT(*) FROM posts p
            JOIN threads t ON p.thread_id = t.id
            WHERE t.forum_id = p_forum_id
        ),
        last_post_at = (
            SELECT MAX(p.created_at) FROM posts p
            JOIN threads t ON p.thread_id = t.id
            WHERE t.forum_id = p_forum_id
        ),
        last_post_id = (
            SELECT p.id FROM posts p
            JOIN threads t ON p.thread_id = t.id
            WHERE t.forum_id = p_forum_id
            ORDER BY p.created_at DESC LIMIT 1
        ),
        updated_at = NOW()
    WHERE id = p_forum_id;
END;
$$ LANGUAGE plpgsql;

-- 5. Trigger to update forum stats on thread insert/update/delete
CREATE OR REPLACE FUNCTION trigger_update_forum_stats()
RETURNS TRIGGER AS $$
BEGIN
    IF TG_OP = 'INSERT' OR TG_OP = 'UPDATE' THEN
        IF NEW.forum_id IS NOT NULL THEN
            PERFORM update_forum_stats(NEW.forum_id);
        END IF;
    ELSIF TG_OP = 'DELETE' THEN
        IF OLD.forum_id IS NOT NULL THEN
            PERFORM update_forum_stats(OLD.forum_id);
        END IF;
    END IF;
    RETURN NULL;
END;
$$ LANGUAGE plpgsql;

DROP TRIGGER IF EXISTS trigger_threads_forum_stats ON threads;
CREATE TRIGGER trigger_threads_forum_stats
    AFTER INSERT OR UPDATE OR DELETE ON threads
    FOR EACH ROW EXECUTE FUNCTION trigger_update_forum_stats();

-- 6. Trigger to update forum stats on post insert/delete
CREATE OR REPLACE FUNCTION trigger_update_forum_stats_post()
RETURNS TRIGGER AS $$
DECLARE
    v_forum_id UUID;
BEGIN
    SELECT t.forum_id INTO v_forum_id FROM threads t WHERE t.id = NEW.thread_id;
    IF v_forum_id IS NOT NULL THEN
        PERFORM update_forum_stats(v_forum_id);
    END IF;
    RETURN NULL;
END;
$$ LANGUAGE plpgsql;

DROP TRIGGER IF EXISTS trigger_posts_forum_stats ON posts;
CREATE TRIGGER trigger_posts_forum_stats
    AFTER INSERT OR DELETE ON posts
    FOR EACH ROW EXECUTE FUNCTION trigger_update_forum_stats_post();

-- 7. Create default forums for existing categories
INSERT INTO forums (id, category_id, name, slug, description, icon, color, sort_order)
SELECT 
    gen_random_uuid(),
    c.id,
    c.name,
    c.slug,
    c.description,
    c.icon,
    c.color,
    c.sort_order
FROM categories c
WHERE c.is_active = TRUE
ON CONFLICT (category_id, slug) DO NOTHING;

-- 8. Migrate existing threads to their category's forum
UPDATE threads t
SET forum_id = f.id
FROM forums f
WHERE t.category_id = f.category_id
  AND t.forum_id IS NULL
  AND f.name = (SELECT name FROM categories WHERE id = t.category_id);
