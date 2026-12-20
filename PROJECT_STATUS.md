# Orqio Project Status

## Completed Modules
- PostgreSQL normalized schema & RLS migration (`backend/migrations/0001_initial_schema.sql`)
- `orqio-core` (Config, Argon2id, AES-256-GCM, JWT + refresh token rotation, CSRF, Meta HMAC-SHA256, normalization, strict `{{variable}}` rendering)
- `orqio-db` (Repositories scoped by `profile_id` with PostgreSQL Row-Level Security transaction binding)
- `orqio-providers` (Google Gmail OAuth + REST API, Lettre SMTP, Meta WhatsApp Cloud API + 24h customer window policy check + template sync, Simulation Mode)
- `orqio-worker` (PostgreSQL `FOR UPDATE SKIP LOCKED` persistent job queue, backoff with jitter, dead-lettering, interrupted job recovery, stateful workflow executor)
- `orqio-api` (Axum REST API `/api/v1`, OpenAPI 3.1.0 + Swagger UI `/api/docs`, Auth, Profiles, Email, WhatsApp, CRM, Templates, Campaigns, Automations, System & Backup endpoints)
- `frontend` (Next.js App Router, TypeScript, Tailwind v4, shadcn/ui, KokonutUI, Bklit UI charts, React Hook Form + Zod, OpenAPI-generated `openapi.types.ts`, all 25 routes)
- `infra` (Dockerfiles, Docker Compose, Caddyfile HTTPS reverse proxy, `backup.sh` and `restore.sh`)

## Currently In Development
- None (all core milestones implemented)

## Pending Features
- Live Docker Compose verification on a Linux VPS (`docker` is not installed in the local macOS workspace)
- Live external Gmail OAuth & Meta WhatsApp Graph API smoke tests with production credentials (verified via `SIMULATION_MODE=true` locally)

## Known Issues
- `docker` and `caddy` binaries are not installed in the local macOS environment, so `infra/docker-compose.yml` and `infra/Caddyfile` have not been executed locally.

## Test Results
- `cargo test --workspace --no-fail-fast`: **7 passed, 0 failed**
  - `orqio-core`: 5 unit tests passed (`test_normalization`, `test_meta_webhook_signature`, `test_encrypt_decrypt_roundtrip`, `test_template_variables`, `test_password_hash_and_verify`)
  - `orqio-api`: 2 integration tests passed (`test_end_to_end_multi_profile_isolation_and_automation`, `test_campaigns_suppression_wait_steps_and_queue_recovery`)
- `frontend`: `pnpm lint` passed (0 errors), `pnpm build` passed (25 routes compiled and optimized)
- `orqio-api` + `orqio-worker` live check: `/api/v1/system/health` (`database_ok: true`, healthy worker heartbeat), `/api/v1/openapi.json`, and `/api/docs/` verified
- `infra/scripts/backup.sh` + `restore.sh`: Verified against `orqio_test` database

## Next Implementation Tasks
1. Deploy to target Linux VPS using `DEPLOYMENT.md` and run `docker compose --env-file ../.env up -d --build`.
2. Configure `GOOGLE_OAUTH_CLIENT_ID`, `GOOGLE_OAUTH_CLIENT_SECRET`, and Meta WhatsApp credentials in production with `SIMULATION_MODE=false`.
