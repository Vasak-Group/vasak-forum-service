-- Reportes de hilos y mensajes

CREATE TYPE report_target AS ENUM ('thread', 'post');
CREATE TYPE report_status AS ENUM ('pending', 'resolved');

CREATE TABLE reports (
    id UUID PRIMARY KEY DEFAULT uuid_generate_v4(),
    reporter_id UUID NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    target_type report_target NOT NULL,
    thread_id UUID NOT NULL REFERENCES threads(id) ON DELETE CASCADE,
    post_id UUID REFERENCES posts(id) ON DELETE CASCADE,
    reason VARCHAR(500) NOT NULL,
    status report_status NOT NULL DEFAULT 'pending',
    resolved_by UUID REFERENCES users(id) ON DELETE SET NULL,
    resolution_note VARCHAR(500),
    resolved_at TIMESTAMPTZ,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    CONSTRAINT report_target_check CHECK (
        (target_type = 'thread' AND post_id IS NULL) OR
        (target_type = 'post' AND post_id IS NOT NULL)
    )
);

-- Un reporte por persona y objetivo: los NULL no chocan en un UNIQUE común.
CREATE UNIQUE INDEX uq_reports_thread_reporter
    ON reports (reporter_id, thread_id) WHERE post_id IS NULL;
CREATE UNIQUE INDEX uq_reports_post_reporter
    ON reports (reporter_id, post_id) WHERE post_id IS NOT NULL;
CREATE INDEX idx_reports_status_created ON reports (status, created_at DESC);
CREATE INDEX idx_reports_post_id ON reports (post_id) WHERE post_id IS NOT NULL;

CREATE TRIGGER update_reports_updated_at BEFORE UPDATE ON reports
    FOR EACH ROW EXECUTE FUNCTION update_updated_at_column();
