-- Resources schema for XenForo-style Resource Manager
-- Migration: 20261215000001_resources_schema.sql

-- 1. Resource categories (like forums but for resources)
CREATE TABLE IF NOT EXISTS resource_categories (
    id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    category_id UUID NOT NULL REFERENCES categories(id) ON DELETE CASCADE,
    name VARCHAR(100) NOT NULL,
    slug VARCHAR(100) NOT NULL,
    description TEXT,
    icon VARCHAR(50),
    color VARCHAR(7),
    sort_order INTEGER NOT NULL DEFAULT 0,
    resource_count BIGINT NOT NULL DEFAULT 0,
    is_active BOOLEAN NOT NULL DEFAULT TRUE,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    UNIQUE(category_id, slug)
);

CREATE INDEX idx_resource_categories_category_id ON resource_categories(category_id);
CREATE INDEX idx_resource_categories_is_active ON resource_categories(is_active);
CREATE INDEX idx_resource_categories_sort_order ON resource_categories(sort_order);

-- 2. Resources (external links only, like XenForo RM)
CREATE TABLE IF NOT EXISTS resources (
    id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    category_id UUID NOT NULL REFERENCES resource_categories(id) ON DELETE CASCADE,
    author_id UUID NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    title VARCHAR(200) NOT NULL,
    slug VARCHAR(250) NOT NULL,
    description TEXT NOT NULL,
    external_url TEXT NOT NULL,
    version_string VARCHAR(50),
    download_count BIGINT NOT NULL DEFAULT 0,
    view_count BIGINT NOT NULL DEFAULT 0,
    rating NUMERIC(3,2) NOT NULL DEFAULT 0,
    review_count BIGINT NOT NULL DEFAULT 0,
    is_featured BOOLEAN NOT NULL DEFAULT FALSE,
    is_active BOOLEAN NOT NULL DEFAULT TRUE,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    UNIQUE(category_id, slug)
);

CREATE INDEX idx_resources_category_id ON resources(category_id);
CREATE INDEX idx_resources_author_id ON resources(author_id);
CREATE INDEX idx_resources_is_active ON resources(is_active);
CREATE INDEX idx_resources_download_count ON resources(download_count DESC);
CREATE INDEX idx_resources_view_count ON resources(view_count DESC);
CREATE INDEX idx_resources_rating ON resources(rating DESC);
CREATE INDEX idx_resources_created_at ON resources(created_at DESC);

-- 3. Resource versions
CREATE TABLE IF NOT EXISTS resource_versions (
    id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    resource_id UUID NOT NULL REFERENCES resources(id) ON DELETE CASCADE,
    version_string VARCHAR(50) NOT NULL,
    changelog TEXT,
    file_url TEXT,
    file_size BIGINT,
    is_default BOOLEAN NOT NULL DEFAULT FALSE,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE INDEX idx_resource_versions_resource_id ON resource_versions(resource_id);
CREATE INDEX idx_resource_versions_is_default ON resource_versions(is_default) WHERE is_default = TRUE;

-- 5. Resource reviews
CREATE TABLE IF NOT EXISTS resource_reviews (
    id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    resource_id UUID NOT NULL REFERENCES resources(id) ON DELETE CASCADE,
    author_id UUID NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    rating INTEGER NOT NULL CHECK (rating >= 1 AND rating <= 5),
    title VARCHAR(200) NOT NULL,
    content TEXT NOT NULL,
    is_approved BOOLEAN NOT NULL DEFAULT TRUE,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    UNIQUE(resource_id, author_id)
);

CREATE INDEX idx_resource_reviews_resource_id ON resource_reviews(resource_id);
CREATE INDEX idx_resource_reviews_author_id ON resource_reviews(author_id);
CREATE INDEX idx_resource_reviews_is_approved ON resource_reviews(is_approved) WHERE is_approved = TRUE;

-- 3. Resource tags
CREATE TABLE IF NOT EXISTS resource_tags (
    id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    resource_id UUID NOT NULL REFERENCES resources(id) ON DELETE CASCADE,
    name VARCHAR(50) NOT NULL,
    slug VARCHAR(50) NOT NULL,
    UNIQUE(resource_id, name)
);

CREATE INDEX idx_resource_tags_resource_id ON resource_tags(resource_id);

-- 4. Resource reviews (updated_at trigger)
DROP TRIGGER IF EXISTS update_resource_reviews_updated_at ON resource_reviews;
CREATE TRIGGER update_resource_reviews_updated_at
    BEFORE UPDATE ON resource_reviews
    FOR EACH ROW EXECUTE FUNCTION update_updated_at_column();

-- Resource updated_at trigger
DROP TRIGGER IF EXISTS update_resources_updated_at ON resources;
CREATE TRIGGER update_resources_updated_at
    BEFORE UPDATE ON resources
    FOR EACH ROW EXECUTE FUNCTION update_updated_at_column();

-- Resource category updated_at trigger
DROP TRIGGER IF EXISTS update_resource_categories_updated_at ON resource_categories;
CREATE TRIGGER update_resource_categories_updated_at
    BEFORE UPDATE ON resource_categories
    FOR EACH ROW EXECUTE FUNCTION update_updated_at_column();

-- Function to update resource stats
CREATE OR REPLACE FUNCTION update_resource_stats(p_resource_id UUID)
RETURNS VOID AS $$
BEGIN
    UPDATE resources SET
        download_count = (
            SELECT COUNT(*) FROM resource_versions 
            WHERE resource_id = p_resource_id AND file_url IS NOT NULL
        ),
        view_count = (
            SELECT COUNT(*) FROM resource_versions 
            WHERE resource_id = p_resource_id
        ),
        rating = (
            SELECT COALESCE(AVG(rating)::numeric(3,2), 0) 
            FROM resource_reviews 
            WHERE resource_id = p_resource_id AND is_approved = TRUE
        ),
        review_count = (
            SELECT COUNT(*) FROM resource_reviews 
            WHERE resource_id = p_resource_id AND is_approved = TRUE
        ),
        updated_at = NOW()
    WHERE id = p_resource_id;
END;
$$ LANGUAGE plpgsql;

-- Trigger to update resource stats on version insert/update/delete
CREATE OR REPLACE FUNCTION trigger_update_resource_stats()
RETURNS TRIGGER AS $$
BEGIN
    IF TG_OP = 'INSERT' OR TG_OP = 'UPDATE' THEN
        IF NEW.resource_id IS NOT NULL THEN
            PERFORM update_resource_stats(NEW.resource_id);
        END IF;
    ELSIF TG_OP = 'DELETE' THEN
        IF OLD.resource_id IS NOT NULL THEN
            PERFORM update_resource_stats(OLD.resource_id);
        END IF;
    END IF;
    RETURN NULL;
END;
$$ LANGUAGE plpgsql;

DROP TRIGGER IF EXISTS trigger_resource_versions_stats ON resource_versions;
CREATE TRIGGER trigger_resource_versions_stats
    AFTER INSERT OR UPDATE OR DELETE ON resource_versions
    FOR EACH ROW EXECUTE FUNCTION trigger_update_resource_stats();

-- Trigger to update resource stats on review insert/update/delete
CREATE OR REPLACE FUNCTION trigger_update_resource_stats_review()
RETURNS TRIGGER AS $$
BEGIN
    IF TG_OP = 'INSERT' OR TG_OP = 'UPDATE' THEN
        IF NEW.resource_id IS NOT NULL THEN
            PERFORM update_resource_stats(NEW.resource_id);
        END IF;
    ELSIF TG_OP = 'DELETE' THEN
        IF OLD.resource_id IS NOT NULL THEN
            PERFORM update_resource_stats(OLD.resource_id);
        END IF;
    END IF;
    RETURN NULL;
END;
$$ LANGUAGE plpgsql;

DROP TRIGGER IF EXISTS trigger_resource_reviews_stats ON resource_reviews;
CREATE TRIGGER trigger_resource_reviews_stats
    AFTER INSERT OR UPDATE OR DELETE ON resource_reviews
    FOR EACH ROW EXECUTE FUNCTION trigger_update_resource_stats_review();

-- Trigger for updated_at on resource_versions
DROP TRIGGER IF EXISTS update_resource_versions_updated_at ON resource_versions;
CREATE TRIGGER update_resource_versions_updated_at
    BEFORE UPDATE ON resource_versions
    FOR EACH ROW EXECUTE FUNCTION update_updated_at_column();

-- Default resource categories for existing categories
INSERT INTO resource_categories (id, category_id, name, slug, description, icon, color, sort_order)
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
