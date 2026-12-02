#!/usr/bin/env bash
set -euo pipefail

: "${PRODUCTION_DATABASE_URL:?Set PRODUCTION_DATABASE_URL to the production PostgreSQL connection URL}"
: "${BACKUP_ENCRYPTION_PASSPHRASE:?Set BACKUP_ENCRYPTION_PASSPHRASE to a strong backup encryption passphrase}"

command -v pg_dump >/dev/null || { echo "pg_dump is required" >&2; exit 1; }
command -v pg_restore >/dev/null || { echo "pg_restore is required" >&2; exit 1; }
command -v gpg >/dev/null || { echo "gpg is required" >&2; exit 1; }

output_dir="${BACKUP_OUTPUT_DIR:-backup-output}"
mkdir -p "$output_dir"
chmod 700 "$output_dir"
umask 077

temp_dir="$(mktemp -d)"
trap 'rm -rf "$temp_dir"' EXIT

timestamp="$(date -u +%Y%m%dT%H%M%SZ)"
dump_file="$temp_dir/woodyz-${timestamp}.dump"
backup_file="$output_dir/woodyz-${timestamp}.dump.gpg"

pg_dump --format=custom --no-owner --no-acl --file "$dump_file" "$PRODUCTION_DATABASE_URL"
pg_restore --list "$dump_file" >/dev/null
printf '%s' "$BACKUP_ENCRYPTION_PASSPHRASE" \
  | gpg --batch --yes --pinentry-mode loopback --passphrase-fd 0 \
      --symmetric --cipher-algo AES256 --compress-algo none \
      --output "$backup_file" "$dump_file"

test -s "$backup_file"
echo "Encrypted PostgreSQL backup created: $backup_file"
