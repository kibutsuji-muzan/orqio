# Orqio Project Status

## Completed Modules
- PostgreSQL normalized schema & RLS migrations (`backend/migrations/0001_initial_schema.sql`, `backend/migrations/0002_google_maps_places.sql`, `backend/migrations/0003_system_secrets.sql`)
- `orqio-core` (Config, Argon2id, AES-256-GCM, JWT + refresh token rotation, CSRF, Meta HMAC-SHA256, normalization, strict `{{variable}}` rendering)
- `orqio-db` (Repositories scoped by `profile_id` with PostgreSQL Row-Level Security transaction binding, including `places_repo`)
- `orqio-providers` (Google Gmail OAuth + REST API, Lettre SMTP, Meta WhatsApp Cloud API + 24h customer window policy check + template sync, Google Places API New + website email enrichment + categorization, Simulation Mode)
- `orqio-worker` (PostgreSQL `FOR UPDATE SKIP LOCKED` persistent job queue, backoff with jitter, dead-lettering, interrupted job recovery, stateful workflow executor)
- `orqio-api` (Axum REST API `/api/v1`, OpenAPI 3.1.0 + Swagger UI `/api/docs`, Auth, Profiles, Email, WhatsApp, CRM, Maps & Places Discovery, Templates, Campaigns, Automations, System & Backup endpoints)
- `frontend` (Next.js App Router, TypeScript, Tailwind v4, NyayBhakt v3.1.0 Bento design system, shadcn/ui, KokonutUI, Bklit UI charts + semi-circular gauge, `@shadcn-map/map` OpenStreetMap/Leaflet + `@vis.gl/react-google-maps`, React Hook Form + Zod, OpenAPI-generated `openapi.types.ts`, all 28 routes)
- `infra` (Dockerfiles, Docker Compose, Caddyfile HTTPS reverse proxy, `backup.sh` and `restore.sh`)

## Currently In Development
- None (all core milestones implemented)

## Pending Features
- Live Docker Compose verification on a Linux VPS (`docker` is not installed in the local macOS workspace)
- Live external Gmail OAuth & Meta WhatsApp Graph API smoke tests with production credentials (verified via `SIMULATION_MODE=true` locally)

## Known Issues
- `docker` and `caddy` binaries are not installed in the local macOS environment, so `infra/docker-compose.yml` and `infra/Caddyfile` have not been executed locally.

## Test Results
- `cargo test --workspace --no-fail-fast`: **10 passed, 0 failed**
  - `orqio-core`: 5 unit tests passed (`test_normalization`, `test_meta_webhook_signature`, `test_encrypt_decrypt_roundtrip`, `test_template_variables`, `test_password_hash_and_verify`)
  - `orqio-providers`: 2 unit tests passed (`test_categorize_place_types`, `test_extract_email_from_html`)
  - `orqio-api`: 3 integration tests passed (`test_end_to_end_multi_profile_isolation_and_automation`, `test_campaigns_suppression_wait_steps_and_queue_recovery`, `test_google_maps_places_discovery_isolation_and_crm_import`)
- `frontend`: `pnpm lint` passed (0 errors, 0 warnings), `pnpm build` passed (26 routes compiled and optimized, including `/p/[profileId]/places`)
- `orqio-api` + `orqio-worker` live check: `/api/v1/system/health` (`database_ok: true`, healthy worker heartbeat), `/api/v1/openapi.json`, and `/api/docs/` verified
- `infra/scripts/backup.sh` + `restore.sh`: Verified against `orqio_test` database

## Next Implementation Tasks
1. Deploy to target Linux VPS using `DEPLOYMENT.md` and run `docker compose --env-file ../.env up -d --build`.
2. Configure Google OAuth Client ID/Secret, Google Places/Maps API keys, and Meta WhatsApp credentials directly inside Global Settings (`/settings`) or per Profile Settings/Integrations with `SIMULATION_MODE=false`.
