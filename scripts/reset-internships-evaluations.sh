#!/usr/bin/env bash
set -euo pipefail

# Selective wipe of internship / evaluation data for testing.
#
# Usage:
#   ./scripts/reset-internships-evaluations.sh
#   WIPE=member CONFIRM=1 ./scripts/reset-internships-evaluations.sh
#   WIPE=catalog CONFIRM=1 ./scripts/reset-internships-evaluations.sh
#   WIPE=all CONFIRM=1 ./scripts/reset-internships-evaluations.sh
#   DATABASE_URL=postgres://... ./scripts/reset-internships-evaluations.sh
#   COMPOSE_FILE=docker-compose.prod.yml ./scripts/reset-internships-evaluations.sh
#
# WIPE values (skip interactive menu when set):
#   member  — member internships + evaluation requests (active, completed, abandoned)
#   catalog — internship templates, evaluation points, categories
#   all     — both

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
REPO_ROOT="$(cd "$SCRIPT_DIR/.." && pwd)"

COMPOSE_FILE="${COMPOSE_FILE:-docker-compose.prod.yml}"
POSTGRES_SERVICE="${POSTGRES_SERVICE:-postgres}"
SQL_FILE="${SQL_FILE:-$REPO_ROOT/backend/scripts/reset-internships-evaluations.sql}"
CONFIRM="${CONFIRM:-0}"
WIPE="${WIPE:-}"

if [[ "$COMPOSE_FILE" != /* ]]; then
  COMPOSE_FILE="$REPO_ROOT/$COMPOSE_FILE"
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

if [[ ! -f "$SQL_FILE" ]]; then
  echo "SQL file not found: $SQL_FILE"
  exit 1
fi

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

psql_exec() {
  if [[ "$USE_COMPOSE" -eq 1 ]]; then
    docker compose -f "$COMPOSE_FILE" exec -T "$POSTGRES_SERVICE" \
      psql -v ON_ERROR_STOP=1 -U "$POSTGRES_USER" -d "$POSTGRES_DB" "$@"
  else
    psql "$DATABASE_URL" -v ON_ERROR_STOP=1 "$@"
  fi
}

count_query() {
  local query="$1"
  psql_exec -tAc "$query" | tr -d '[:space:]'
}

print_counts() {
  echo "  member_internships:                         $(count_query "SELECT COUNT(*)::text FROM member_internships;")"
  echo "  internship_preceptor_requests:              $(count_query "SELECT COUNT(*)::text FROM internship_preceptor_requests;")"
  echo "  internship_preceptor_request_evaluations:   $(count_query "SELECT COUNT(*)::text FROM internship_preceptor_request_evaluations;")"
  echo "  internships (templates):                    $(count_query "SELECT COUNT(*)::text FROM internships;")"
  echo "  evaluation_points:                          $(count_query "SELECT COUNT(*)::text FROM evaluation_points;")"
  echo "  evaluation_point_categories:                $(count_query "SELECT COUNT(*)::text FROM evaluation_point_categories;")"
  echo "  internship_evaluation_points (assignments): $(count_query "SELECT COUNT(*)::text FROM internship_evaluation_points;")"
}

choose_wipe_targets() {
  local member_count
  member_count="$(count_query "SELECT COUNT(*)::text FROM member_internships;")"

  echo "What do you want to wipe from '$POSTGRES_DB'?"
  echo
  echo "  1) Member internships + evaluation requests"
  echo "     (active, completed, abandoned/cancelled)"
  echo "  2) Catalog"
  echo "     (internship templates, evaluation points, categories)"
  echo "  3) Everything (1 + 2)"
  echo "  4) Cancel"
  echo
  read -r -p "Choice [1-4]: " choice

  case "$choice" in
    1)
      WIPE_MEMBER=1
      WIPE_CATALOG=0
      ;;
    2)
      WIPE_MEMBER=0
      WIPE_CATALOG=1
      if [[ "${member_count:-0}" != "0" ]]; then
        echo
        echo "Member internships reference catalog templates and must be removed first."
        read -r -p "Also wipe member internships + evaluation requests? [Y/n]: " include_member
        if [[ -z "$include_member" || "$include_member" =~ ^[Yy]$ ]]; then
          WIPE_MEMBER=1
        else
          echo "Aborted. Remove member internships first (option 1) or choose option 3."
          exit 1
        fi
      fi
      ;;
    3)
      WIPE_MEMBER=1
      WIPE_CATALOG=1
      ;;
    4|"")
      echo "Aborted."
      exit 0
      ;;
    *)
      echo "Invalid choice: $choice"
      exit 1
      ;;
  esac
}

resolve_wipe_flags() {
  case "$WIPE" in
    "")
      choose_wipe_targets
      ;;
    member)
      WIPE_MEMBER=1
      WIPE_CATALOG=0
      ;;
    catalog)
      WIPE_MEMBER=0
      WIPE_CATALOG=1
      local member_count
      member_count="$(count_query "SELECT COUNT(*)::text FROM member_internships;")"
      if [[ "${member_count:-0}" != "0" ]]; then
        echo "WIPE=catalog requires empty member_internships (${member_count} rows)."
        echo "Use WIPE=all or WIPE=member first."
        exit 1
      fi
      ;;
    all)
      WIPE_MEMBER=1
      WIPE_CATALOG=1
      ;;
    *)
      echo "Invalid WIPE value: $WIPE (expected member, catalog, or all)"
      exit 1
      ;;
  esac
}

describe_selection() {
  echo "Selected wipe targets:"
  if [[ "$WIPE_MEMBER" -eq 1 ]]; then
    echo "  - Member internships + evaluation requests"
  fi
  if [[ "$WIPE_CATALOG" -eq 1 ]]; then
    echo "  - Catalog (templates, evaluation points, categories)"
  fi
  echo
  echo "Current row counts:"
  print_counts
  echo
}

resolve_wipe_flags
describe_selection

if [[ "$CONFIRM" != "1" ]]; then
  read -r -p "Type RESET to continue: " answer
  if [[ "$answer" != "RESET" ]]; then
    echo "Aborted."
    exit 1
  fi
fi

echo "Deleting..."
# Pipe SQL from the host — psql -f would look inside the Docker container.
psql_exec \
  -v wipe_member="$WIPE_MEMBER" \
  -v wipe_catalog="$WIPE_CATALOG" \
  < "$SQL_FILE"

echo "Done."
print_counts
