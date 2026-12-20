# Orqio Architecture

## High-Level Topology

```text
Browser / Webhook Caller
        │
        ▼
  Caddy Reverse Proxy (HTTPS / TLS)
   ├── /api/*  ──► Rust Axum API (orqio-api :8080)
   └── /*      ──► Next.js App Router (frontend :3000)
                        │
                        ▼
               PostgreSQL 16+ (RLS + Persistent Queue)
                        ▲
                        │
               Rust Worker (orqio-worker)
                 ├── EmailProvider (Gmail API / SMTP)
                 └── WhatsAppProvider (Meta Cloud API)
```

## Rust Backend Workspace (`backend/`)

- `crates/core`: Configuration (`AppConfig`), error taxonomy (`AppError`), AES-256-GCM credential encryption, Argon2id password hashing, JWT access + rotating refresh tokens, HMAC-SHA256 webhook signature & CSRF helpers, email/phone normalization, and strict `{{variable}}` template rendering.
- `crates/db`: SQLx connection pool, embedded SQL migrations (`backend/migrations/`), RLS transaction context (`app.current_profile_id` / `app.bypass_rls`), and normalized repository modules scoped by `profile_id`.
- `crates/providers`: Provider trait abstractions (`EmailProvider`, `WhatsAppProvider`) with `GmailProvider`, `SmtpProvider`, and `MetaWhatsAppProvider`, supporting both live provider HTTP/SMTP transport and explicit `SIMULATION_MODE=true` testing.
- `crates/worker`: Persistent queue consumer (`FOR UPDATE SKIP LOCKED`), interrupted-job recovery, exponential backoff with jitter, dead-letter handling, scheduled campaign & workflow trigger runner, and stateful workflow step executor (`condition`, `action`, `wait`, `branch`, `stop`).
- `crates/api`: Versioned REST API under `/api/v1`, `utoipa` + `utoipa-swagger-ui` OpenAPI docs (`/api/docs`), Cookie + Bearer JWT authentication, CSRF validation, security headers, CORS, and body/timeout limits.

## Multi-Profile Tenant Isolation

1. **API Layer**: Every profile-scoped route calls `auth.require_profile_access(&state, profile_id, min_role)` verifying global admin privilege or `profile_memberships` membership.
2. **Database Layer**: Every profile-owned table includes `profile_id` with foreign keys, composite lookups, and PostgreSQL Row-Level Security policies (`orqio_current_profile_id()` / `orqio_rls_bypass()`).
3. **Credential Isolation**: Secrets (OAuth tokens, SMTP passwords, Meta App Secret, Meta Access Token) are encrypted with AES-256-GCM using `ENCRYPTION_MASTER_KEY` from the server environment; the master key is never stored in PostgreSQL and decrypted credentials are never returned to frontend JavaScript.
