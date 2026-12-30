#!/usr/bin/env bash
set -euo pipefail

# Reset the Oscar database: back up, drop the schema, re-apply every migration.
#
# Applies every *.sql in backend/migrations in filename order and records them
# in schema_migrations, so ./scripts/apply-migrations.sh picks up cleanly
# afterwards. Never hardcode the migration list here.
#
# Usage:
#   ./scripts/reset-db.sh
#   COMPOSE_FILE=docker-compose.yml ./scripts/reset-db.sh
#   DATABASE_URL=postgres://... ./scripts/reset-db.sh
#   SKIP_BACKUP=1 CONFIRM=1 ./scripts/reset-db.sh
#   DRY_RUN=1 ./scripts/reset-db.sh
#
# Environment:
#   COMPOSE_FILE       Docker Compose file (default: docker-compose.prod.yml)
#   POSTGRES_SERVICE   Postgres service name (default: postgres)
#   BACKEND_SERVICE    Backend service to stop/start around the reset (default: backend)
#   POSTGRES_USER      Database user (default: oscar)
#   POSTGRES_DB        Database name (default: oscar)
#   DATABASE_URL       If set, use local psql/pg_dump instead of Docker Compose
#   MIGRATIONS_DIR     Migration directory (default: backend/migrations)
#   SKIP_BACKUP=1      Do not take a pg_dump first
#   BACKUP_RETENTION_DAYS  Earlier backup_before_reset_*.sql dumps older than this are
#                      deleted before the new one is written (default: 14)
#   CONFIRM=1          Skip the interactive "type RESET" prompt
#   DRY_RUN=1          Print what would happen, touch nothing

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
REPO_ROOT="$(cd "$SCRIPT_DIR/.." && pwd)"

COMPOSE_FILE="${COMPOSE_FILE:-docker-compose.prod.yml}"
POSTGRES_SERVICE="${POSTGRES_SERVICE:-postgres}"
BACKEND_SERVICE="${BACKEND_SERVICE:-backend}"
MIGRATIONS_DIR="${MIGRATIONS_DIR:-$REPO_ROOT/backend/migrations}"
SKIP_BACKUP="${SKIP_BACKUP:-0}"
CONFIRM="${CONFIRM:-0}"
DRY_RUN="${DRY_RUN:-0}"

if [[ "$COMPOSE_FILE" != /* ]]; then
  COMPOSE_FILE="$REPO_ROOT/$COMPOSE_FILE"
fi
if [[ "$MIGRATIONS_DIR" != /* ]]; then
  MIGRATIONS_DIR="$REPO_ROOT/$MIGRATIONS_DIR"
fi

if [[ "${1:-}" == "-h" || "${1:-}" == "--help" ]]; then
  sed -n '3,28p' "${BASH_SOURCE[0]}" | sed 's/^# \{0,1\}//'
  exit 0
fi

# Optional: fall back to .env for POSTGRES_USER / POSTGRES_DB / DATABASE_URL.
# Values already present in the environment win — otherwise passing
# DATABASE_URL=... on the command line would be silently overridden by .env.
env_fallback() {
  local key="$1" value
  [[ -n "${!key:-}" ]] && return 0
  value="$(grep -E "^${key}=" "$REPO_ROOT/.env" | tail -n1 | cut -d= -f2- || true)"
  value="${value%\"}"; value="${value#\"}"
  value="${value%\'}"; value="${value#\'}"
  [[ -n "$value" ]] && export "$key=$value"
  return 0
}

# Remember whether the caller supplied DATABASE_URL before .env can fill it in.
URL_FROM_CALLER=0
if [[ -n "${DATABASE_URL:-}" ]]; then URL_FROM_CALLER=1; fi

if [[ -f "$REPO_ROOT/.env" ]]; then
  env_fallback POSTGRES_USER
  env_fallback POSTGRES_DB
  env_fallback DATABASE_URL
fi

POSTGRES_USER="${POSTGRES_USER:-oscar}"
POSTGRES_DB="${POSTGRES_DB:-oscar}"

USE_COMPOSE=0
if [[ -z "${DATABASE_URL:-}" ]]; then
  if [[ ! -f "$COMPOSE_FILE" ]]; then
    echo "Compose file not found: $COMPOSE_FILE"
    echo "Set DATABASE_URL or COMPOSE_FILE to a valid compose file."
    exit 1
  fi
  USE_COMPOSE=1
fi

# psql or pg_dump is missing locally, as on a server that only has Docker. Fall back to the
# compose Postgres container only when DATABASE_URL came from .env (not the caller) and points
# at this host or the compose service — then it names that container's database. Anything else
# would silently run against a different database than the one asked for.
if [[ "$USE_COMPOSE" -eq 0 ]] && { ! command -v psql >/dev/null 2>&1 || ! command -v pg_dump >/dev/null 2>&1; }; then
  url_rest="${DATABASE_URL#*://}"
  url_host="${url_rest#*@}"
  url_host="${url_host%%[:/?]*}"
  if [[ "$URL_FROM_CALLER" -eq 1 ]]; then
    echo "psql/pg_dump not found, and DATABASE_URL was passed explicitly."
    echo "Install the PostgreSQL client, or drop DATABASE_URL to use the compose Postgres container."
    exit 1
  fi
  if [[ "$url_host" != "localhost" && "$url_host" != "127.0.0.1" && "$url_host" != "$POSTGRES_SERVICE" ]]; then
    echo "psql/pg_dump not found, and DATABASE_URL points at '$url_host', not the compose Postgres."
    echo "Install the PostgreSQL client to reach that server."
    exit 1
  fi
  if [[ ! -f "$COMPOSE_FILE" ]]; then
    echo "psql/pg_dump not found and compose file not found: $COMPOSE_FILE"
    echo "Install the PostgreSQL client or set COMPOSE_FILE to a valid compose file."
    exit 1
  fi
  case "$url_rest" in
    *@*)
      url_user="${url_rest%%@*}"
      url_user="${url_user%%:*}"
      if [[ -n "$url_user" ]]; then POSTGRES_USER="$url_user"; fi
      ;;
  esac
  url_hostpart="${url_rest#*@}"
  url_db="${url_hostpart#*/}"
  url_db="${url_db%%\?*}"
  if [[ "$url_db" != "$url_hostpart" && -n "$url_db" ]]; then POSTGRES_DB="$url_db"; fi
  echo "psql/pg_dump not found locally; using database '$POSTGRES_DB' as '$POSTGRES_USER' via service '$POSTGRES_SERVICE' in $COMPOSE_FILE"
  USE_COMPOSE=1
fi

if [[ ! -d "$MIGRATIONS_DIR" ]]; then
  echo "Migrations directory not found: $MIGRATIONS_DIR"
  exit 1
fi

MIGRATION_FILES=()
while IFS= read -r line; do
  MIGRATION_FILES+=("$line")
done < <(find "$MIGRATIONS_DIR" -maxdepth 1 -type f -name '*.sql' | sort)

if [[ ${#MIGRATION_FILES[@]} -eq 0 ]]; then
  echo "No migration files found in $MIGRATIONS_DIR"
  exit 1
fi

psql_exec() {
  if [[ "$USE_COMPOSE" -eq 1 ]]; then
    docker compose -f "$COMPOSE_FILE" exec -T "$POSTGRES_SERVICE" \
      psql -v ON_ERROR_STOP=1 -U "$POSTGRES_USER" -d "$POSTGRES_DB" "$@"
  else
    psql "$DATABASE_URL" -v ON_ERROR_STOP=1 "$@"
  fi
}

pg_dump_exec() {
  if [[ "$USE_COMPOSE" -eq 1 ]]; then
    docker compose -f "$COMPOSE_FILE" exec -T "$POSTGRES_SERVICE" \
      pg_dump -U "$POSTGRES_USER" -d "$POSTGRES_DB"
  else
    pg_dump "$DATABASE_URL"
  fi
}

where="database '$POSTGRES_DB'"
if [[ "$USE_COMPOSE" -eq 1 ]]; then
  where="$where in service '$POSTGRES_SERVICE' ($(basename "$COMPOSE_FILE"))"
else
  where="$where via DATABASE_URL"
fi

echo "This will WIPE $where"
echo "and re-apply ${#MIGRATION_FILES[@]} migrations from $MIGRATIONS_DIR."

if [[ "$DRY_RUN" == "1" ]]; then
  echo
  echo "[dry-run] Would stop backend, back up, drop schema public, then apply:"
  for migration in "${MIGRATION_FILES[@]}"; do
    echo "[dry-run]   -> $(basename "$migration")"
  done
  exit 0
fi

if [[ "$CONFIRM" != "1" ]]; then
  read -r -p "Type RESET to continue: " confirm
  if [[ "$confirm" != "RESET" ]]; then
    echo "Aborted."
    exit 1
  fi
fi

if [[ "$USE_COMPOSE" -eq 1 ]]; then
  echo "Stopping backend..."
  docker compose -f "$COMPOSE_FILE" stop "$BACKEND_SERVICE"
fi

timestamp="$(date +%Y%m%d_%H%M%S)"
backup_file="$REPO_ROOT/backup_before_reset_${timestamp}.sql"

if [[ "$SKIP_BACKUP" != "1" ]]; then
  # The dump holds every personal record in the database: readable by the owner only,
  # and earlier dumps do not pile up next to it.
  old_backups_days="${BACKUP_RETENTION_DAYS:-14}"
  find "$REPO_ROOT" -maxdepth 1 -type f -name 'backup_before_reset_*.sql' \
    -mtime "+$old_backups_days" -print -delete | sed 's/^/Removed old backup: /'
  echo "Creating backup: $backup_file"
  (umask 077; pg_dump_exec > "$backup_file")
  if [[ ! -s "$backup_file" ]]; then
    echo "Backup is empty — aborting before touching the schema."
    echo "Re-run with SKIP_BACKUP=1 if that is intentional."
    exit 1
  fi
else
  echo "Skipping backup (SKIP_BACKUP=1)."
fi

echo "Resetting schema..."
psql_exec -c "DROP SCHEMA public CASCADE; CREATE SCHEMA public;"

echo "Creating migration history table..."
psql_exec <<'SQL'
CREATE TABLE IF NOT EXISTS schema_migrations (
    version TEXT PRIMARY KEY,
    applied_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);
SQL

echo "Applying ${#MIGRATION_FILES[@]} migrations..."
for migration in "${MIGRATION_FILES[@]}"; do
  version="$(basename "$migration")"
  echo "  -> $version"
  psql_exec < "$migration"
  psql_exec -c "INSERT INTO schema_migrations (version) VALUES ('${version//\'/\'\'}');"
done

if [[ "$USE_COMPOSE" -eq 1 ]]; then
  echo "Starting backend..."
  docker compose -f "$COMPOSE_FILE" start "$BACKEND_SERVICE"
fi

echo "Done."
if [[ "$SKIP_BACKUP" != "1" ]]; then
  echo "Backup saved at: $backup_file"
fi
