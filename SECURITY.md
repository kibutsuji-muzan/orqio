# Security Policy

## Reporting a Vulnerability

If you discover a security vulnerability in Orqio, please do **not** open a public GitHub issue. Report it privately via GitHub Security Advisories or by contacting the repository maintainers directly with reproduction steps, impact, and any suggested fix.

## Production Deployment Checklist

Before deploying Orqio or exposing it to the internet:

1. **Generate unique cryptographic secrets** (never reuse `.env.example` placeholders):
   - `ENCRYPTION_MASTER_KEY` (`openssl rand -hex 32`)
   - `JWT_ACCESS_SECRET` (at least 32 random bytes)
   - `JWT_REFRESH_SECRET` (at least 32 random bytes, distinct from `JWT_ACCESS_SECRET`)
   - `CSRF_SECRET` (at least 32 random bytes, distinct from JWT secrets)
   - `POSTGRES_PASSWORD` (strong random password)
2. **Disable simulation and debug endpoints**:
   - Set `APP_ENV=production`
   - Set `SIMULATION_MODE=false`
   - Set `COOKIE_SECURE=true` behind HTTPS
   - Keep `ENABLE_SWAGGER` unset (Swagger UI & `/api/v1/openapi.json` are disabled in production by default)
3. **Protect webhook endpoints**:
   - Always configure the Meta WhatsApp `app_secret` so `X-Hub-Signature-256` verification is enforced on every webhook delivery. Unsigned webhooks are rejected outside simulation mode.
4. **Never commit secrets or backups**:
   - `.env`, private keys (`*.pem`, `*.key`, `*.p12`, `*.p8`, `*.pfx`), local SQLite/DB files, service-account JSON credentials, and `infra/backups/` are gitignored.
   - Rotate any API key, OAuth secret, or password immediately if it is ever exposed in logs, chat, or git history.
5. **Provision your own admin account**:
   - Orqio has no hardcoded default credentials. The first account registered on a fresh database becomes `super_admin`; self-registration is disabled automatically afterward unless explicitly re-enabled in Global Settings.

## Built-In Security Controls

- Argon2id password hashing and AES-256-GCM encryption at rest for provider credentials and OAuth tokens.
- Short-lived JWT access tokens + rotating refresh tokens with reuse detection (revokes the full token family on replay).
- CSRF protection on cookie-authenticated state-changing requests.
- Profile-scoped authorization checks plus PostgreSQL Row-Level Security (RLS) helpers.
- Strict same-origin validation on Google OAuth `redirect_after` targets.
- SSRF hardening on website email enrichment (private/loopback/link-local/IPv4-mapped IPv6 blocking, DNS resolution check, redirects disabled).
- CSV formula-injection escaping on contact exports and sandboxed `iframe` rendering for HTML email previews.
- `pg_dump` credentials passed via `PG*` environment variables instead of command-line arguments.
