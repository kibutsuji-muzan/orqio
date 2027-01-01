-- Per-profile email cooldown and batch pacing controls

ALTER TABLE profile_settings
    ADD COLUMN IF NOT EXISTS email_cooldown_min_seconds INTEGER NOT NULL DEFAULT 30
        CHECK (email_cooldown_min_seconds >= 0),
    ADD COLUMN IF NOT EXISTS email_cooldown_max_seconds INTEGER NOT NULL DEFAULT 90
        CHECK (email_cooldown_max_seconds >= email_cooldown_min_seconds),
    ADD COLUMN IF NOT EXISTS email_batch_size INTEGER NOT NULL DEFAULT 25
        CHECK (email_batch_size >= 0),
    ADD COLUMN IF NOT EXISTS email_batch_pause_minutes INTEGER NOT NULL DEFAULT 30
        CHECK (email_batch_pause_minutes >= 0);
