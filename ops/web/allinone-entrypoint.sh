#!/usr/bin/env bash
# Single-container entrypoint for Playmat (XMage server + web client behind Caddy on PORT, default 8080).
# Persists all state under /data (db, cards-db, logs, saved) and honours PUID/PGID when started as root
# (e.g. Unraid defaults PUID=99, PGID=100).
set -euo pipefail

DATA_DIR="${PLAYMAT_DATA_DIR:-/data}"
export XMAGE_HOME="${XMAGE_HOME:-/opt/playmat}"
export XMAGE_TRUSTED_PROXIES="${XMAGE_TRUSTED_PROXIES:-127.0.0.1}"
export XDG_DATA_HOME="/tmp/caddy-data"
export XDG_CONFIG_HOME="/tmp/caddy-config"

mkdir -p "$DATA_DIR/db" "$DATA_DIR/cards-db" "$DATA_DIR/logs" "$DATA_DIR/saved" "$DATA_DIR/updates" "$DATA_DIR/selfplay"
mkdir -p "$XDG_DATA_HOME" "$XDG_CONFIG_HOME"

run_as=()
if [ "$(id -u)" -eq 0 ]; then
  target_uid="${PUID:-$(id -u xmage)}"
  target_gid="${PGID:-$(id -g xmage)}"
  case "$target_uid" in ''|*[!0-9]*) echo "playmat: PUID must be numeric (got '$target_uid')" >&2; exit 1 ;; esac
  case "$target_gid" in ''|*[!0-9]*) echo "playmat: PGID must be numeric (got '$target_gid')" >&2; exit 1 ;; esac

  chown -R "${target_uid}:${target_gid}" "$DATA_DIR" "$XMAGE_HOME/config" "$XDG_DATA_HOME" "$XDG_CONFIG_HOME"
  run_as=(setpriv --reuid="$target_uid" --regid="$target_gid" --clear-groups)
fi

caddy_pid=""
server_pid=""

shutdown() {
  if [ -n "$server_pid" ]; then kill -TERM "$server_pid" 2>/dev/null || true; fi
  if [ -n "$caddy_pid" ]; then kill -TERM "$caddy_pid" 2>/dev/null || true; fi
  if [ -n "$server_pid" ]; then wait "$server_pid" 2>/dev/null || true; fi
  if [ -n "$caddy_pid" ]; then wait "$caddy_pid" 2>/dev/null || true; fi
  exit 0
}
trap shutdown TERM INT

"${run_as[@]}" caddy run --config /etc/caddy/Caddyfile.allinone --adapter caddyfile &
caddy_pid=$!

"${run_as[@]}" xmage-server &
server_pid=$!

# Exit as soon as either process exits so Docker can restart the container
set +e
wait -n "$caddy_pid" "$server_pid"
rc=$?
set -e

if kill -0 "$server_pid" 2>/dev/null; then
  kill -TERM "$server_pid" 2>/dev/null || true
  wait "$server_pid" 2>/dev/null || true
fi
if kill -0 "$caddy_pid" 2>/dev/null; then
  kill -TERM "$caddy_pid" 2>/dev/null || true
  wait "$caddy_pid" 2>/dev/null || true
fi

exit "$rc"
