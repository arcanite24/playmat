#!/bin/sh
# Pure-Rust Playmat server entrypoint.
# Launches playmat-gateway directly as PID 1 in standalone mode (XMAGE_GATEWAY_JAVA_URL=none).
# Variables ending in _FILE are read from a mounted secret file instead.
set -eu

APP=${XMAGE_HOME:-/opt/xmage}
DB_DIR=${XMAGE_PLATFORM_DB_DIR:-$APP/db}
CARDS_DIR=$APP/cards-db

die() { echo "xmage-server: $*" >&2; exit 1; }

# VAR_FILE wins over VAR, so secrets can come from mounted files.
from_file() {
  eval "file=\${${1}_FILE:-}"
  if [ -n "$file" ]; then
    [ -r "$file" ] || die "${1}_FILE=$file is not readable"
    eval "$1=\$(cat \"\$file\")"
    # shellcheck disable=SC2163 # $1 names the secret variable to export
    export "$1"
  fi
}

for secret in \
  XMAGE_ADMIN_PASSWORD \
  XMAGE_MAIL_PASSWORD \
  XMAGE_MAILGUN_API_KEY \
  XMAGE_DISCORD_WEBHOOK \
  XMAGE_DISCORD_STAFF_WEBHOOK \
  XMAGE_GITHUB_CLIENT_SECRET \
  XMAGE_GITHUB_TOKEN \
  XMAGE_OIDC_CLIENT_SECRET \
  XMAGE_TURNSTILE_SECRET \
  XMAGE_KOFI_TOKEN \
  XMAGE_GITHUB_SPONSORS_SECRET
do
  from_file "$secret"
done

is_bool() { [ "$1" = true ] || [ "$1" = false ]; }
is_uint() { case "$1" in ''|*[!0-9]*) return 1 ;; *) return 0 ;; esac; }

REPLAYS=${XMAGE_REPLAYS:-true}
is_bool "$REPLAYS" || die "XMAGE_REPLAYS must be true or false (got '$REPLAYS')"

ACCESS=${XMAGE_ACCESS:-open}
case "$ACCESS" in
  open|allowlist) ;;
  *) die "XMAGE_ACCESS must be open or allowlist (got '$ACCESS')" ;;
esac
if [ "$ACCESS" = allowlist ] && [ "${XMAGE_AUTH:-false}" != true ]; then
  die "XMAGE_ACCESS=allowlist needs XMAGE_AUTH=true"
fi

ALLOWLIST=${XMAGE_ALLOWLIST:-}
case "$ALLOWLIST" in
  @*) [ -r "${ALLOWLIST#@}" ] || die "XMAGE_ALLOWLIST file ${ALLOWLIST#@} cannot be read" ;;
esac

SIGN_ON_HEADER=${XMAGE_AUTH_TRUSTED_HEADER:-}
PASSWORD_SIGNIN=${XMAGE_PASSWORD_SIGNIN:-true}
STRIP_DOMAIN=${XMAGE_TRUSTED_HEADER_STRIP_DOMAIN:-false}
is_bool "$PASSWORD_SIGNIN" || die "XMAGE_PASSWORD_SIGNIN must be true or false (got '$PASSWORD_SIGNIN')"
is_bool "$STRIP_DOMAIN" || die "XMAGE_TRUSTED_HEADER_STRIP_DOMAIN must be true or false (got '$STRIP_DOMAIN')"
case "$SIGN_ON_HEADER" in
  *[!A-Za-z0-9-]*) die "XMAGE_AUTH_TRUSTED_HEADER must be a header name like Remote-User (got '$SIGN_ON_HEADER')" ;;
esac
if [ -n "$SIGN_ON_HEADER" ] && [ "${XMAGE_AUTH:-false}" != true ]; then
  die "XMAGE_AUTH_TRUSTED_HEADER needs XMAGE_AUTH=true"
fi
if [ -z "$SIGN_ON_HEADER" ] && [ "$PASSWORD_SIGNIN" = false ]; then
  die "XMAGE_PASSWORD_SIGNIN=false needs XMAGE_AUTH_TRUSTED_HEADER"
fi

OIDC_ONLY=${XMAGE_OIDC_ONLY:-false}
is_bool "$OIDC_ONLY" || die "XMAGE_OIDC_ONLY must be true or false (got '$OIDC_ONLY')"
if [ "$OIDC_ONLY" = true ]; then
  [ -n "${XMAGE_OIDC_DISCOVERY:-}" ] && [ -n "${XMAGE_OIDC_CLIENT_ID:-}" ] && [ -n "${XMAGE_OIDC_CLIENT_SECRET:-}" ] \
    || die "XMAGE_OIDC_ONLY=true needs XMAGE_OIDC_DISCOVERY, XMAGE_OIDC_CLIENT_ID, and XMAGE_OIDC_CLIENT_SECRET"
  [ -n "${XMAGE_PUBLIC_URL:-}" ] || die "XMAGE_OIDC_ONLY=true needs XMAGE_PUBLIC_URL"
  [ "${XMAGE_AUTH:-false}" = true ] || die "XMAGE_OIDC_ONLY=true needs XMAGE_AUTH=true"
fi

case "${XMAGE_SEASON_START:-}" in
  ''|[0-9][0-9][0-9][0-9]-[0-1][0-9]-[0-3][0-9]) ;;
  *) die "XMAGE_SEASON_START must be a date like 2026-11-01 (got '$XMAGE_SEASON_START')" ;;
esac
case "${XMAGE_SEASON_MONTHS:-}" in
  ''|[1-9]|1[0-9]|2[0-4]) ;;
  *) die "XMAGE_SEASON_MONTHS must be 1 to 24 (got '$XMAGE_SEASON_MONTHS')" ;;
esac

mkdir -p "$DB_DIR" "$CARDS_DIR" "$APP/logs" "$APP/saved/replays" "$APP/saved/host-games"

# Install the image's prebuilt catalog.sqlite into cards-db whenever .build-id changes.
if [ -f "$APP/.build-id" ]; then
  build_id=$(cat "$APP/.build-id")
  if [ "$(cat "$CARDS_DIR/.build-id" 2>/dev/null || true)" != "$build_id" ]; then
    if [ -f "$APP/cards-prebuilt/catalog.sqlite" ]; then
      echo "xmage-server: installing catalog.sqlite for build $build_id"
      cp "$APP/cards-prebuilt/catalog.sqlite" "$CARDS_DIR/catalog.sqlite.tmp"
      mv "$CARDS_DIR/catalog.sqlite.tmp" "$CARDS_DIR/catalog.sqlite"
      printf '%s\n' "$build_id" > "$CARDS_DIR/.build-id"
    fi
  fi
fi

[ -n "${XMAGE_ADMIN_PASSWORD:-}" ] || echo "xmage-server: XMAGE_ADMIN_PASSWORD is not set; admin login is disabled"

unset XMAGE_CAREER_EXPORT
export XMAGE_GATEWAY_JAVA_URL=none
export XMAGE_GATEWAY_LISTEN=${XMAGE_GATEWAY_LISTEN:-0.0.0.0:17180}
export XMAGE_GATEWAY_TRUSTED_PROXIES=${XMAGE_GATEWAY_TRUSTED_PROXIES:-${XMAGE_TRUSTED_PROXIES:-127.0.0.1,::1}}
export XMAGE_ROUTE_DEFAULT=${XMAGE_ROUTE_DEFAULT:-rust}
export XMAGE_ROUTE_CAREERPAYOUTS=${XMAGE_ROUTE_CAREERPAYOUTS:-rust}
export XMAGE_RUST_HOST=${XMAGE_RUST_HOST:-on}

export XMAGE_PLATFORM_DB_DIR="$DB_DIR"
export XMAGE_PLATFORM_CATALOG=${XMAGE_PLATFORM_CATALOG:-$CARDS_DIR/catalog.sqlite}
export XMAGE_PLATFORM_DECKS=${XMAGE_PLATFORM_DECKS:-$DB_DIR/web_decks.db}
export XMAGE_PLATFORM_ADMIN=${XMAGE_PLATFORM_ADMIN:-$DB_DIR/web_admin.db}
export XMAGE_PLATFORM_REPORTS=${XMAGE_PLATFORM_REPORTS:-$DB_DIR/web_reports.db}
export XMAGE_PLATFORM_SUPPORT=${XMAGE_PLATFORM_SUPPORT:-$DB_DIR/support.db}
export XMAGE_PLATFORM_ACCOUNTS=${XMAGE_PLATFORM_ACCOUNTS:-$DB_DIR/authorized_user.db}
export XMAGE_PLATFORM_CAREER=${XMAGE_PLATFORM_CAREER:-$DB_DIR/career.db}
export XMAGE_PLATFORM_CAREER_CONTENT=${XMAGE_PLATFORM_CAREER_CONTENT:-$APP/career-content}
export XMAGE_PLATFORM_LADDER_DIR=${XMAGE_PLATFORM_LADDER_DIR:-$APP/data/ladder}
if [ -n "${XMAGE_AI_NET_PATH:-}" ]; then
  export XMAGE_AI_NET_PATH
elif [ -f "$APP/models/mythic.pmnet" ]; then
  export XMAGE_AI_NET_PATH="$APP/models/mythic.pmnet"
fi
export XMAGE_RUST_HOST_RECORDS=${XMAGE_RUST_HOST_RECORDS:-$APP/saved/host-games}
export XMAGE_GATEWAY_TOTALS=${XMAGE_GATEWAY_TOTALS:-$APP/saved/gateway-totals.json}
export XMAGE_REPLAYS_DIR=${XMAGE_REPLAYS_DIR:-$APP/saved/replays}
if [ "$REPLAYS" = true ]; then
  export XMAGE_RUST_HOST_REPLAYS=${XMAGE_RUST_HOST_REPLAYS:-$XMAGE_REPLAYS_DIR}
fi

cd "$APP"
echo "xmage-server: starting standalone playmat-gateway on $XMAGE_GATEWAY_LISTEN"
exec playmat-gateway
