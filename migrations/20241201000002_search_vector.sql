-- Search vector migration for full-text search
-- Run with: sqlx migrate run

-- Add search_vector column to threads table
ALTER TABLE threads ADD COLUMN search_vector tsvector;

-- Create GIN index for full-text search
CREATE INDEX idx_threads_search_vector ON threads USING GIN (search_vector);

-- Function to update search_vector from title and content
CREATE OR REPLACE FUNCTION update_thread_search_vector()
RETURNS TRIGGER AS $$
BEGIN
    NEW.search_vector := 
        setweight(to_tsvector('spanish', COALESCE(NEW.title, '')), 'A') ||
        setweight(to_tsvector('spanish', COALESCE(NEW.content, '')), 'B');
    RETURN NEW;
END;
$$ language 'plpgsql';

-- Trigger to update search_vector on insert/update
CREATE TRIGGER update_thread_search_vector_trigger
    BEFORE INSERT OR UPDATE ON threads
    FOR EACH ROW EXECUTE FUNCTION update_thread_search_vector();

-- Populate search_vector for existing threads
UPDATE threads SET search_vector = 
    setweight(to_tsvector('spanish', COALESCE(title, '')), 'A') ||
    setweight(to_tsvector('spanish', COALESCE(content, '')), 'B');

-- Also add search for users (username, display_name)
ALTER TABLE users ADD COLUMN search_vector tsvector;
CREATE INDEX idx_users_search_vector ON users USING GIN (search_vector);

CREATE OR REPLACE FUNCTION update_user_search_vector()
RETURNS TRIGGER AS $$
BEGIN
    NEW.search_vector := 
        setweight(to_tsvector('spanish', COALESCE(NEW.username, '')), 'A') ||
        setweight(to_tsvector('spanish', COALESCE(NEW.display_name, '')), 'B');
    RETURN NEW;
END;
$$ language 'plpgsql';

CREATE TRIGGER update_user_search_vector_trigger
    BEFORE INSERT OR UPDATE ON users
    FOR EACH ROW EXECUTE FUNCTION update_user_search_vector();

UPDATE users SET search_vector = 
    setweight(to_tsvector('spanish', COALESCE(username, '')), 'A') ||
    setweight(to_tsvector('spanish', COALESCE(display_name, '')), 'B');

-- Add search for categories
ALTER TABLE categories ADD COLUMN search_vector tsvector;
CREATE INDEX idx_categories_search_vector ON categories USING GIN (search_vector);

CREATE OR REPLACE FUNCTION update_category_search_vector()
RETURNS TRIGGER AS $$
BEGIN
    NEW.search_vector := 
        setweight(to_tsvector('spanish', COALESCE(NEW.name, '')), 'A') ||
        setweight(to_tsvector('spanish', COALESCE(NEW.description, '')), 'B');
    RETURN NEW;
END;
$$ language 'plpgsql';

CREATE TRIGGER update_category_search_vector_trigger
    BEFORE INSERT OR UPDATE ON categories
    FOR EACH ROW EXECUTE FUNCTION update_category_search_vector();

UPDATE categories SET search_vector = 
    setweight(to_tsvector('spanish', COALESCE(name, '')), 'A') ||
    setweight(to_tsvector('spanish', COALESCE(description, '')), 'B');