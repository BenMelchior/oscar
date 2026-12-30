#!/usr/bin/env bash
set -euo pipefail

# Apply pending SQL migrations without wiping the database.
#
# Usage:
#   ./scripts/apply-migrations.sh
#   COMPOSE_FILE=docker-compose.prod.yml ./scripts/apply-migrations.sh
#   DATABASE_URL=postgres://... ./scripts/apply-migrations.sh
#   DRY_RUN=1 ./scripts/apply-migrations.sh
#
# Existing production DB (schema already applied, no tracking table yet):
#   BASELINE=1 ./scripts/apply-migrations.sh
#   ./scripts/apply-migrations.sh

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
REPO_ROOT="$(cd "$SCRIPT_DIR/.." && pwd)"

COMPOSE_FILE="${COMPOSE_FILE:-docker-compose.prod.yml}"
POSTGRES_SERVICE="${POSTGRES_SERVICE:-postgres}"
MIGRATIONS_DIR="${MIGRATIONS_DIR:-$REPO_ROOT/backend/migrations}"
BASELINE="${BASELINE:-0}"
DRY_RUN="${DRY_RUN:-0}"

# Resolve relative paths against the repo root so the script works from any cwd.
if [[ "$COMPOSE_FILE" != /* ]]; then
  COMPOSE_FILE="$REPO_ROOT/$COMPOSE_FILE"
fi
if [[ "$MIGRATIONS_DIR" != /* ]]; then
  MIGRATIONS_DIR="$REPO_ROOT/$MIGRATIONS_DIR"
fi

usage() {
  cat <<'EOF'
Apply pending Oscar SQL migrations (incremental, no data wipe).

Environment:
  COMPOSE_FILE       Docker Compose file (default: docker-compose.prod.yml)
  POSTGRES_SERVICE   Postgres service name (default: postgres)
  POSTGRES_USER      Database user (default: oscar)
  POSTGRES_DB        Database name (default: oscar)
  DATABASE_URL       If set, use local psql instead of Docker Compose
  MIGRATIONS_DIR     Migration directory (default: backend/migrations)
  BASELINE=1         Mark all current migration files as applied without running SQL
  DRY_RUN=1          Print actions only

Examples:
  ./scripts/apply-migrations.sh
  COMPOSE_FILE=docker-compose.prod.yml ./scripts/apply-migrations.sh
  BASELINE=1 ./scripts/apply-migrations.sh && ./scripts/apply-migrations.sh
EOF
}

if [[ "${1:-}" == "-h" || "${1:-}" == "--help" ]]; then
  usage
  exit 0
fi

# Fall back to .env for POSTGRES_USER / POSTGRES_DB / DATABASE_URL. Values already
# present in the environment win — otherwise passing DATABASE_URL=... on the command
# line would be silently overridden by .env.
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

# psql is missing locally, as on a server that only has Docker. Fall back to the compose
# Postgres container only when DATABASE_URL came from .env (not the caller) and points at this
# host or the compose service — then it names that container's database. Anything else would
# silently run against a different database than the one asked for.
if [[ "$USE_COMPOSE" -eq 0 ]] && ! command -v psql >/dev/null 2>&1; then
  url_rest="${DATABASE_URL#*://}"
  url_host="${url_rest#*@}"
  url_host="${url_host%%[:/?]*}"
  if [[ "$URL_FROM_CALLER" -eq 1 ]]; then
    echo "psql not found, and DATABASE_URL was passed explicitly."
    echo "Install psql, or drop DATABASE_URL to use the compose Postgres container."
    exit 1
  fi
  if [[ "$url_host" != "localhost" && "$url_host" != "127.0.0.1" && "$url_host" != "$POSTGRES_SERVICE" ]]; then
    echo "psql not found, and DATABASE_URL points at '$url_host', not the compose Postgres."
    echo "Install psql to reach that server."
    exit 1
  fi
  if [[ ! -f "$COMPOSE_FILE" ]]; then
    echo "psql not found and compose file not found: $COMPOSE_FILE"
    echo "Install psql or set COMPOSE_FILE to a valid compose file."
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
  echo "psql not found locally; using database '$POSTGRES_DB' as '$POSTGRES_USER' via service '$POSTGRES_SERVICE' in $COMPOSE_FILE"
  USE_COMPOSE=1
fi

if [[ ! -d "$MIGRATIONS_DIR" ]]; then
  echo "Migrations directory not found: $MIGRATIONS_DIR"
  exit 1
fi

# Plain read loop rather than `mapfile` — macOS ships bash 3.2, which lacks it.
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

psql_query() {
  psql_exec -tAc "$1"
}

ensure_migrations_table() {
  if [[ "$DRY_RUN" == "1" ]]; then
    echo "[dry-run] Ensure schema_migrations table exists"
    return
  fi
  psql_exec <<'SQL'
CREATE TABLE IF NOT EXISTS schema_migrations (
    version TEXT PRIMARY KEY,
    applied_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);
SQL
}

is_applied() {
  local version="$1"
  local result
  result="$(psql_query "SELECT 1 FROM schema_migrations WHERE version = '${version//\'/\'\'}' LIMIT 1;" | tr -d '[:space:]')"
  [[ "$result" == "1" ]]
}

mark_applied() {
  local version="$1"
  if [[ "$DRY_RUN" == "1" ]]; then
    echo "[dry-run] Record applied: $version"
    return
  fi
  psql_exec -c "INSERT INTO schema_migrations (version) VALUES ('${version//\'/\'\'}');"
}

schema_exists() {
  local result
  result="$(psql_query "SELECT to_regclass('public.users') IS NOT NULL;" | tr -d '[:space:]')"
  [[ "$result" == "t" ]]
}

applied_count() {
  psql_query "SELECT COUNT(*)::text FROM schema_migrations;" | tr -d '[:space:]'
}

ensure_migrations_table

if [[ "$BASELINE" == "1" ]]; then
  echo "Baselining migration history (no SQL will be executed)..."
  for migration in "${MIGRATION_FILES[@]}"; do
    version="$(basename "$migration")"
    if is_applied "$version"; then
      echo "  skip (already recorded): $version"
    else
      echo "  record: $version"
      mark_applied "$version"
    fi
  done
  echo "Baseline complete."
  exit 0
fi

if [[ "$DRY_RUN" != "1" ]]; then
  count="$(applied_count || echo 0)"
  if [[ "${count:-0}" == "0" ]] && schema_exists; then
    echo "Database already has schema but no migration history."
    echo "Run once with BASELINE=1, then run this script again to apply new migrations:"
    echo "  BASELINE=1 $0"
    exit 1
  fi
fi

pending=0
for migration in "${MIGRATION_FILES[@]}"; do
  version="$(basename "$migration")"
  if is_applied "$version"; then
    echo "skip: $version"
    continue
  fi

  pending=1
  echo "apply: $version"
  if [[ "$DRY_RUN" == "1" ]]; then
    mark_applied "$version"
    continue
  fi

  psql_exec < "$migration"
  mark_applied "$version"
done

if [[ "$pending" -eq 0 ]]; then
  echo "No pending migrations."
else
  echo "Migrations applied."
fi
