-- Notification preferences table extension
-- Add preference fields to notifications table

-- Add muted column (can mute specific notification types)
ALTER TABLE notifications ADD COLUMN IF NOT EXISTS muted BOOLEAN DEFAULT FALSE;

-- Add frequency column (instant, digest, disabled)
ALTER TABLE notifications ADD COLUMN IF NOT EXISTS frequency VARCHAR(20) DEFAULT 'instant';

-- Add types_preferred column (JSONB array of preferred notification types)
ALTER TABLE notifications ADD COLUMN IF NOT EXISTS types_preferred JSONB DEFAULT '[]'::jsonb;

-- Add index for muted queries
CREATE INDEX IF NOT EXISTS idx_notifications_muted ON notifications(muted) WHERE muted IS TRUE;

-- Add index for frequency queries
CREATE INDEX IF NOT EXISTS idx_notifications_frequency ON notifications(frequency);

-- Comment: Notification preferences for user customization
-- Features: Mute specific types, frequency control, preferred types filtering
