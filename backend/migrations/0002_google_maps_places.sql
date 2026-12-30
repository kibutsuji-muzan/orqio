-- Google Maps & Places Discovery Migration

ALTER TABLE integrations DROP CONSTRAINT IF EXISTS integrations_channel_check;
ALTER TABLE integrations ADD CONSTRAINT integrations_channel_check
    CHECK (channel IN ('email', 'whatsapp', 'maps'));

ALTER TABLE integrations DROP CONSTRAINT IF EXISTS integrations_provider_check;
ALTER TABLE integrations ADD CONSTRAINT integrations_provider_check
    CHECK (provider IN ('gmail', 'smtp', 'meta_whatsapp', 'google_maps'));

CREATE TABLE IF NOT EXISTS discovered_places (
    id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    profile_id UUID NOT NULL REFERENCES profiles(id) ON DELETE CASCADE,
    google_place_id TEXT NOT NULL,
    name TEXT NOT NULL,
    category TEXT NOT NULL DEFAULT 'Other Businesses',
    primary_type TEXT,
    types_json JSONB NOT NULL DEFAULT '[]'::jsonb,
    formatted_address TEXT,
    phone TEXT,
    email TEXT,
    website TEXT,
    google_maps_uri TEXT,
    latitude DOUBLE PRECISION NOT NULL,
    longitude DOUBLE PRECISION NOT NULL,
    rating DOUBLE PRECISION,
    user_rating_count INTEGER,
    business_status TEXT,
    source_query TEXT NOT NULL DEFAULT '',
    imported_contact_id UUID REFERENCES contacts(id) ON DELETE SET NULL,
    raw_json JSONB NOT NULL DEFAULT '{}'::jsonb,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    UNIQUE (profile_id, google_place_id)
);

CREATE INDEX IF NOT EXISTS idx_discovered_places_profile ON discovered_places(profile_id, category, created_at DESC);
CREATE TRIGGER trg_discovered_places_updated_at BEFORE UPDATE ON discovered_places FOR EACH ROW EXECUTE FUNCTION set_updated_at();

ALTER TABLE discovered_places ENABLE ROW LEVEL SECURITY;
CREATE POLICY p_rls_discovered_places ON discovered_places
    USING (orqio_rls_bypass() OR profile_id = orqio_current_profile_id())
    WITH CHECK (orqio_rls_bypass() OR profile_id = orqio_current_profile_id());
