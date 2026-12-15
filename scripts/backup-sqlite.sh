#!/usr/bin/env bash
set -euo pipefail

ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
DB_PATH="${1:-$ROOT_DIR/backend/data/orderblock.db}"
BACKUP_DIR="${2:-$ROOT_DIR/backend/data/backups}"
STAMP="$(date -u +%Y%m%dT%H%M%SZ)"
BACKUP_FILE="$BACKUP_DIR/orderblock-$STAMP.db"

if [ ! -f "$DB_PATH" ]; then
  echo "Database not found: $DB_PATH" >&2
  exit 1
fi

mkdir -p "$BACKUP_DIR"
sqlite3 "$DB_PATH" "VACUUM INTO '$BACKUP_FILE';"
INTEGRITY="$(sqlite3 "$BACKUP_FILE" "PRAGMA integrity_check;")"
if [ "$INTEGRITY" != "ok" ]; then
  echo "Backup integrity check failed: $INTEGRITY" >&2
  exit 1
fi

SWAPS="$(sqlite3 "$BACKUP_FILE" "SELECT COUNT(*) FROM swaps;")"
GAPS="$(sqlite3 "$BACKUP_FILE" "SELECT COUNT(*) FROM slot_gaps;")"
echo "Backup verified: $BACKUP_FILE (swaps=$SWAPS, slot_gaps=$GAPS)"
