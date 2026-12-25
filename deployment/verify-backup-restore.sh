#!/usr/bin/env bash
set -euo pipefail

# Verifies an encrypted PostgreSQL backup by restoring into a DISPOSABLE database.
# Usage:
#   BACKUP_FILE=woodyz-20261226T020000Z.dump.gpg \
#   BACKUP_ENCRYPTION_PASSPHRASE='...' \
#   RESTORE_TEST_DATABASE_URL='postgresql://user:pass@localhost:5432/woodyz_restore_test' \
#   bash deployment/verify-backup-restore.sh

: "${BACKUP_FILE:?Set BACKUP_FILE to the encrypted .dump.gpg file path}"
: "${BACKUP_ENCRYPTION_PASSPHRASE:?Set BACKUP_ENCRYPTION_PASSPHRASE}"
: "${RESTORE_TEST_DATABASE_URL:?Set RESTORE_TEST_DATABASE_URL to a disposable empty PostgreSQL database}"

if [[ -n "${PRODUCTION_DATABASE_URL:-}" && "$RESTORE_TEST_DATABASE_URL" == "$PRODUCTION_DATABASE_URL" ]]; then
  echo "Refusing to restore onto PRODUCTION_DATABASE_URL" >&2
  exit 1
fi

command -v pg_restore >/dev/null || { echo "pg_restore is required" >&2; exit 1; }
command -v psql >/dev/null || { echo "psql is required" >&2; exit 1; }
command -v gpg >/dev/null || { echo "gpg is required" >&2; exit 1; }

temp_dir="$(mktemp -d)"
trap 'rm -rf "$temp_dir"' EXIT
dump_file="$temp_dir/restore.dump"

printf '%s' "$BACKUP_ENCRYPTION_PASSPHRASE" \
  | gpg --batch --yes --pinentry-mode loopback --passphrase-fd 0 \
      --decrypt --output "$dump_file" "$BACKUP_FILE"

pg_restore --no-owner --no-acl --clean --if-exists \
  --dbname "$RESTORE_TEST_DATABASE_URL" "$dump_file"

table_count="$(psql "$RESTORE_TEST_DATABASE_URL" -Atc \
  "SELECT COUNT(*) FROM information_schema.tables WHERE table_schema = 'public';")"

echo "Restore verification passed: $table_count tables restored into disposable database."
