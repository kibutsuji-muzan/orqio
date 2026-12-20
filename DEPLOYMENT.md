# Orqio VPS Deployment Guide

## Prerequisites

- Single Linux VPS (2 vCPU, 2-4 GB RAM recommended)
- Docker & Docker Compose v2
- Domain DNS A record pointing to your VPS IP (e.g. `automation.example.com`)

## Installation

1. Clone the repository onto the VPS:
   ```bash
   git clone <repo-url> orqio && cd orqio
   ```
2. Create `.env` from `.env.example`:
   ```bash
   cp .env.example .env
   ```
3. Generate strong cryptographic keys and set `DOMAIN`, `ACME_EMAIL`, `PUBLIC_APP_URL`, `API_PUBLIC_URL`, `POSTGRES_PASSWORD`, and `SIMULATION_MODE=false`:
   ```bash
   openssl rand -hex 32   # ENCRYPTION_MASTER_KEY
   openssl rand -hex 32   # JWT_ACCESS_SECRET
   openssl rand -hex 32   # JWT_REFRESH_SECRET
   openssl rand -hex 32   # CSRF_SECRET
   ```
4. Build and start the stack:
   ```bash
   cd infra
   docker compose --env-file ../.env up -d --build
   ```
5. Open `https://automation.example.com/register` to provision the first administrator account.
6. Log in, create profiles, and connect Gmail OAuth / SMTP and Meta WhatsApp Cloud API per profile.

## Database Backups & Restore

- **Backup** (stores gzipped `pg_dump` in `infra/backups/`, rotates files older than `BACKUP_RETENTION_DAYS`):
  ```bash
  chmod +x infra/scripts/backup.sh infra/scripts/restore.sh
  ./infra/scripts/backup.sh
  ```
- **Automated Daily Cron**:
  ```cron
  0 2 * * * /path/to/orqio/infra/scripts/backup.sh >> /var/log/orqio-backup.log 2>&1
  ```
- **Restore**:
  ```bash
  ./infra/scripts/restore.sh infra/backups/orqio_20261218T020000Z.sql.gz
  ```

## Upgrades

```bash
git pull
cd infra
docker compose --env-file ../.env up -d --build
```
Migrations run automatically on startup.
