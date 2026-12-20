#!/usr/bin/env bash
set -euo pipefail

BACKUP_FILE="${1:?Usage: restore.sh <path-to-orqio_backup.sql.gz>}"
if [ ! -f "$BACKUP_FILE" ]; then
  echo "Backup file not found: $BACKUP_FILE" >&2
  exit 1
fi

if docker compose -f "$(dirname "$0")/../docker-compose.yml" ps database >/dev/null 2>&1; then
  gunzip -c "$BACKUP_FILE" | docker compose -f "$(dirname "$0")/../docker-compose.yml" exec -T database \
    psql -U "${POSTGRES_USER:-orqio}" -d "${POSTGRES_DB:-orqio}"
else
  gunzip -c "$BACKUP_FILE" | psql "${DATABASE_URL:?DATABASE_URL required}"
fi

echo "Database restored from $BACKUP_FILE"
