-- Fix resources schema bugs discovered during review
-- Migration: 20261226000001_fix_resources_schema.sql

-- 1. Add missing updated_at column to resource_versions (trigger already references it)
ALTER TABLE resource_versions
    ADD COLUMN IF NOT EXISTS updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW();

-- 2. Fix update_resource_stats so it does NOT overwrite download_count or view_count
--    with the count of versions. Only rating and review_count should be recomputed here.
CREATE OR REPLACE FUNCTION update_resource_stats(p_resource_id UUID)
RETURNS VOID AS $$
BEGIN
    UPDATE resources SET
        rating = (
            SELECT COALESCE(AVG(rating)::numeric(3,2), 0)
            FROM resource_reviews
            WHERE resource_id = p_resource_id AND is_approved = TRUE
        ),
        review_count = (
            SELECT COUNT(*)
            FROM resource_reviews
            WHERE resource_id = p_resource_id AND is_approved = TRUE
        ),
        updated_at = NOW()
    WHERE id = p_resource_id;
END;
$$ LANGUAGE plpgsql;

-- 3. Remove the version stats trigger since version CRUD no longer recomputes rating/downloads/views
DROP TRIGGER IF EXISTS trigger_resource_versions_stats ON resource_versions;

-- 4. Keep resource_categories.resource_count automatically in sync with active resources
CREATE OR REPLACE FUNCTION update_resource_category_count(p_category_id UUID)
RETURNS VOID AS $$
BEGIN
    UPDATE resource_categories SET
        resource_count = (
            SELECT COUNT(*)
            FROM resources
            WHERE category_id = p_category_id AND is_active = TRUE
        ),
        updated_at = NOW()
    WHERE id = p_category_id;
END;
$$ LANGUAGE plpgsql;

CREATE OR REPLACE FUNCTION trigger_update_resource_category_count()
RETURNS TRIGGER AS $$
BEGIN
    IF TG_OP = 'INSERT' THEN
        PERFORM update_resource_category_count(NEW.category_id);
    ELSIF TG_OP = 'UPDATE' THEN
        IF OLD.category_id IS DISTINCT FROM NEW.category_id THEN
            PERFORM update_resource_category_count(OLD.category_id);
        END IF;
        PERFORM update_resource_category_count(NEW.category_id);
    ELSIF TG_OP = 'DELETE' THEN
        PERFORM update_resource_category_count(OLD.category_id);
    END IF;
    RETURN NULL;
END;
$$ LANGUAGE plpgsql;

DROP TRIGGER IF EXISTS trigger_resources_category_count ON resources;
CREATE TRIGGER trigger_resources_category_count
    AFTER INSERT OR UPDATE OR DELETE ON resources
    FOR EACH ROW EXECUTE FUNCTION trigger_update_resource_category_count();

-- 5. Backfill resource_count for existing resource categories
UPDATE resource_categories rc SET
    resource_count = COALESCE((
        SELECT COUNT(*)
        FROM resources r
        WHERE r.category_id = rc.id AND r.is_active = TRUE
    ), 0);

-- 6. Useful indexes for slug lookup and featured resources
CREATE INDEX IF NOT EXISTS idx_resources_is_featured ON resources(is_featured) WHERE is_featured = TRUE;
CREATE INDEX IF NOT EXISTS idx_resource_categories_slug ON resource_categories(slug);

-- 7. Fix update_forum_stats trigger (threads table has no is_active column)
CREATE OR REPLACE FUNCTION update_forum_stats(p_forum_id UUID)
RETURNS VOID AS $$
BEGIN
    UPDATE forums SET
        thread_count = (SELECT COUNT(*) FROM threads WHERE forum_id = p_forum_id),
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
