# Orqio — Self-Hosted Multi-Profile Communication Automation OS

Orqio is a production-ready, self-hosted Communication Automation OS built to run on a single Linux VPS via Docker Compose. Each **Profile** operates as a completely isolated communication workspace with its own Gmail OAuth / SMTP email account, Meta WhatsApp Business Cloud API credentials, contacts, lists, tags, templates, campaigns, automation workflows, job queues, and activity logs.

## Core Capabilities

- **Multi-Profile Isolation**: Unlimited profiles scoped via `profile_id`, backend authorization checks, and PostgreSQL Row-Level Security (RLS).
- **Email Automation**: Google Gmail OAuth 2.0 (minimal `gmail.send` + `userinfo.email` scopes, encrypted refresh tokens, automatic token refresh) and optional SMTP (`lettre`), plus HTML/plain-text template builder with `{{variable}}` validation, test sends, and attachments.
- **WhatsApp Automation**: Official Meta WhatsApp Cloud API (Graph API), encrypted App Secret & Access Token, template sync, 24-hour customer service window policy enforcement, `X-Hub-Signature-256` webhook verification, deduplication, and delivery/read/inbound message tracking.
- **Mini CRM**: Normalized email/phone deduplication, CSV import & export, custom contact fields, lists, tags, consent audit trail, and suppression lists.
- **Automation Workflow Engine**: Triggers (manual, one-time & recurring schedule, contact created, list added, tag assigned, incoming WhatsApp, API event), conditions, branching, persistent `wait` steps across restarts, dry-run mode, pause/resume, and step-level execution logs.
- **Persistent PostgreSQL Job Queue**: Rust worker with `FOR UPDATE SKIP LOCKED`, idempotency keys, exponential backoff with jitter, dead-letter handling, per-profile concurrency limits, and graceful shutdown.
- **Analytics & Control Panel**: Next.js App Router dashboard using KokonutUI, Bklit UI charts, and shadcn/ui, backed strictly by live PostgreSQL metrics.

## Tech Stack

- **Backend & Worker**: Rust (workspace: Axum, Tokio, SQLx, `utoipa`, `lettre`, `reqwest`, Argon2id, AES-256-GCM, JWT)
- **Database**: PostgreSQL 16+ with Row-Level Security (RLS) and persistent job queue
- **Frontend**: Next.js (App Router), React, TypeScript, Tailwind CSS v4, shadcn/ui, KokonutUI, Bklit UI charts, React Hook Form + Zod, pnpm
- **Infrastructure**: Docker, Docker Compose, Caddy reverse proxy (automatic HTTPS/TLS)

## Repository Structure

```text
orqio/
├── backend/
│   ├── crates/
│   │   ├── core/        # Config, crypto, auth helpers, normalization, templates
│   │   ├── db/          # SQLx pool, RLS transaction context, repositories
│   │   ├── providers/   # Gmail OAuth, SMTP, Meta WhatsApp Cloud API, simulation mode
│   │   ├── api/         # Axum REST API (/api/v1) & Swagger UI (/api/docs)
│   │   └── worker/      # Persistent job queue consumer & workflow executor
│   └── migrations/      # PostgreSQL schema & RLS migrations
├── frontend/            # Next.js App Router dashboard (pnpm)
├── infra/               # Dockerfiles, docker-compose.yml, Caddyfile, backup/restore scripts
├── .env.example         # Environment variable template
└── *.md                 # Architecture, database, API, deployment, design, and status docs
```

## Quick Start (Local Development)

1. Copy `.env.example` to `.env` and configure your PostgreSQL URL and cryptographic keys:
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
6. Open `http://localhost:3000` (Swagger API docs at `http://localhost:8080/api/docs`).

## Production Deployment (Docker Compose)

1. Copy `.env.example` to `.env`, generate strong 32-byte hex keys (`openssl rand -hex 32`), and set your domain, database credentials, and `SIMULATION_MODE=false`.
2. Build and start the full stack:
   ```bash
   cd infra && docker compose --env-file ../.env up -d --build
   ```
3. See [DEPLOYMENT.md](./DEPLOYMENT.md) for full VPS setup, upgrades, and database backup/restore instructions.

## Testing & Verification

```bash
# Backend unit & integration tests (requires TEST_DATABASE_URL / orqio_test)
cd backend && cargo test --workspace --no-fail-fast

# Frontend lint & production build
cd frontend && pnpm lint && pnpm build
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
- [PROJECT_STATUS.md](./PROJECT_STATUS.md)
