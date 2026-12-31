<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="./frontend/public/brand/orqio-logo-dark.svg" />
    <source media="(prefers-color-scheme: light)" srcset="./frontend/public/brand/orqio-logo-light.svg" />
    <img src="./frontend/public/brand/orqio-logo-light.svg" alt="Orqio" height="56" />
  </picture>
</p>

<h3 align="center">One System. Every Channel.</h3>
<p align="center">Self-hosted multi-profile communication automation OS for Gmail, SMTP, WhatsApp Cloud API, Google Places CRM discovery, campaigns, and automated workflows.</p>

---

Each **Profile** in Orqio operates as an isolated communication workspace with its own Gmail OAuth / SMTP email account, Meta WhatsApp Business Cloud API credentials, Google Maps & Places discovery setup, contacts, lists, tags, templates, campaigns, automation workflows, job queues, and activity logs.

## Core Capabilities

- **Multi-Profile Isolation**: Unlimited profiles scoped via `profile_id`, backend authorization checks, and PostgreSQL Row-Level Security (RLS).
- **Email Automation**: Google Gmail OAuth 2.0 (minimal `gmail.send` + `userinfo.email` scopes, encrypted refresh tokens, automatic token refresh) and SMTP (`lettre`), plus HTML/plain-text templates with `{{variable}}` validation, sandboxed preview rendering, test sends, and attachments.
- **WhatsApp Automation**: Official Meta WhatsApp Cloud API (Graph API), encrypted App Secret & Access Token, template sync, 24-hour customer service window policy enforcement, mandatory `X-Hub-Signature-256` webhook verification outside simulation mode, deduplication, and delivery/read/inbound tracking.
- **Google Maps & Places Discovery**: Search businesses by query/category/location, inspect pins on an interactive map, optionally enrich contact emails safely with SSRF-protected fetching, and import directly into CRM lists & tags.
- **Mini CRM**: Normalized email/phone deduplication, CSV import & formula-safe CSV export, custom contact fields, lists, tags, consent audit trail, and suppression lists.
- **Automation Workflow Engine**: Triggers (manual, one-time & recurring schedule, contact created, list added, tag assigned, incoming WhatsApp, API event), conditions, branching, persistent `wait` steps across restarts, dry-run mode, pause/resume, and step-level execution logs.
- **Persistent PostgreSQL Job Queue**: Rust worker with `FOR UPDATE SKIP LOCKED`, idempotency keys, exponential backoff with jitter, dead-letter handling, per-profile concurrency limits, and graceful shutdown.
- **Analytics & Control Panel**: Next.js App Router dashboard using KokonutUI, Bklit UI charts, and shadcn/ui, backed by live PostgreSQL metrics and dark/light theme support.

## Tech Stack

- **Backend & Worker**: Rust (workspace: Axum, Tokio, SQLx, `utoipa`, `lettre`, `reqwest`, Argon2id, AES-256-GCM, JWT)
- **Database**: PostgreSQL 16+ with Row-Level Security (RLS) and persistent job queue
- **Frontend**: Next.js 16 (App Router), React 19, TypeScript, Tailwind CSS v4, shadcn/ui, KokonutUI, Bklit UI charts, React Hook Form + Zod, pnpm
- **Infrastructure**: Docker, Docker Compose, Caddy reverse proxy (automatic HTTPS/TLS)

## Repository Structure

```text
orqio/
├── backend/
│   ├── crates/
│   │   ├── core/        # Config, crypto, auth helpers, normalization, templates
│   │   ├── db/          # SQLx pool, RLS transaction context, repositories
│   │   ├── providers/   # Gmail OAuth, SMTP, Meta WhatsApp, Google Places, simulation mode
│   │   ├── api/         # Axum REST API (/api/v1) & optional Swagger UI (/api/docs)
│   │   └── worker/      # Persistent job queue consumer & workflow executor
│   └── migrations/      # PostgreSQL schema & RLS migrations
├── frontend/
│   ├── public/brand/    # Orqio SVG & PNG brand marks, lockups, and app icons
│   └── src/             # Next.js App Router dashboard (pnpm)
├── infra/               # Dockerfiles, docker-compose.yml, Caddyfile, backup/restore scripts
├── .env.example         # Environment variable template (no real secrets)
├── SECURITY.md          # Security policy, controls, and production checklist
└── *.md                 # Architecture, database, API, deployment, design, and status docs
```

## Quick Start (Local Development)

1. Copy `.env.example` to `.env` and set your PostgreSQL URL and cryptographic keys:
   ```bash
   cp .env.example .env
   ```
   Set `SIMULATION_MODE=true` for local testing without live Google/Meta credentials.
2. Start PostgreSQL and ensure databases `orqio` and `orqio_test` exist.
3. Run the Rust API server (migrations run automatically on startup):
   ```bash
   cd backend && cargo run --bin orqio-api
   ```
4. Run the Rust background worker:
   ```bash
   cd backend && cargo run --bin orqio-worker
   ```
5. Install dependencies and run the Next.js frontend:
   ```bash
   cd frontend && pnpm install && pnpm dev
   ```
6. Open `http://localhost:3000` and register your initial `super_admin` account (there are no default hardcoded credentials; self-registration closes automatically afterward unless enabled in Global Settings).
   - Swagger API docs are available in non-production environments at `http://localhost:8080/api/docs` (disabled in `APP_ENV=production` unless `ENABLE_SWAGGER=true`).

## Production Deployment (Docker Compose)

1. Copy `.env.example` to `.env`, generate unique secrets (`openssl rand -hex 32`), and set `POSTGRES_PASSWORD`, `ENCRYPTION_MASTER_KEY`, `JWT_ACCESS_SECRET`, `JWT_REFRESH_SECRET`, `CSRF_SECRET`, `APP_ENV=production`, `COOKIE_SECURE=true`, `SIMULATION_MODE=false`, and your domain.
2. Build and start the full stack:
   ```bash
   cd infra && docker compose --env-file ../.env up -d --build
   ```
3. Review [SECURITY.md](./SECURITY.md) and [DEPLOYMENT.md](./DEPLOYMENT.md) for hardening, upgrades, and backups.

## Security

Orqio ships with Argon2id password hashing, AES-256-GCM credential encryption at rest, rotating refresh tokens with reuse detection, CSRF protection, strict OAuth redirect validation, mandatory Meta webhook signature verification in production, SSRF hardening (private/reserved IP blocking, DNS check, no redirects), CSV formula-injection escaping, sandboxed HTML template previews, and `PG*` env-var `pg_dump` execution.

See [SECURITY.md](./SECURITY.md) for full details and vulnerability reporting.

## Testing & Verification

```bash
# Backend unit & integration tests (requires TEST_DATABASE_URL / orqio_test)
cd backend && cargo test --workspace --no-fail-fast

# Frontend typecheck, lint & production build
cd frontend && pnpm exec tsc --noEmit && pnpm lint && pnpm build
```

## Backups & Restore

```bash
chmod +x infra/scripts/backup.sh infra/scripts/restore.sh
./infra/scripts/backup.sh
./infra/scripts/restore.sh infra/backups/<backup-file>.sql.gz
```

## Documentation

- [ARCHITECTURE.md](./ARCHITECTURE.md)
- [DATABASE.md](./DATABASE.md)
- [API.md](./API.md)
- [DEPLOYMENT.md](./DEPLOYMENT.md)
- [DESIGN.md](./DESIGN.md)
- [SECURITY.md](./SECURITY.md)
- [PROJECT_STATUS.md](./PROJECT_STATUS.md)
