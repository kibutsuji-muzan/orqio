#!/usr/bin/env bash
set -euo pipefail

BACKUP_DIR="${BACKUP_DIR:-$(cd "$(dirname "$0")/.." && pwd)/backups}"
RETENTION_DAYS="${BACKUP_RETENTION_DAYS:-14}"
TIMESTAMP="$(date -u +%Y%m%dT%H%M%SZ)"
OUT_FILE="${BACKUP_DIR}/orqio_${TIMESTAMP}.sql.gz"

mkdir -p "$BACKUP_DIR"

if docker compose -f "$(dirname "$0")/../docker-compose.yml" ps database >/dev/null 2>&1; then
  docker compose -f "$(dirname "$0")/../docker-compose.yml" exec -T database \
    pg_dump -U "${POSTGRES_USER:-orqio}" -d "${POSTGRES_DB:-orqio}" --clean --if-exists | gzip > "$OUT_FILE"
else
  pg_dump "${DATABASE_URL:?DATABASE_URL required when not running via docker compose}" --clean --if-exists | gzip > "$OUT_FILE"
fi

chmod 600 "$OUT_FILE"
find "$BACKUP_DIR" -type f -name 'orqio_*.sql.gz' -mtime +"$RETENTION_DAYS" -delete
echo "Backup written to $OUT_FILE"
