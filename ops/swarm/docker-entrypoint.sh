#!/bin/sh
set -eu

WORK="${MANA_WORK:-/work}"
BIN_DIR="$WORK/bin"
BIN="$BIN_DIR/playmat-worker"
REPO_DIR="$WORK/repo"
STAMP="$WORK/.image-worker-sha"

mkdir -p "$BIN_DIR" "$REPO_DIR"

IMG_SHA="$(sha256sum /usr/local/bin/playmat-worker | awk '{print $1}')"
CUR_STAMP=""
if [ -f "$STAMP" ]; then
  CUR_STAMP="$(cat "$STAMP" 2>/dev/null || true)"
fi

# Seed writable /work/bin and /work/repo on first boot or whenever the container image itself changed.
# Across normal container restarts, keep any newer Ed25519-verified binary and suites installed by --auto-update.
if [ ! -x "$BIN" ] || [ "$CUR_STAMP" != "$IMG_SHA" ]; then
  cp -f /usr/local/bin/playmat-worker "$BIN.tmp"
  chmod 755 "$BIN.tmp"
  mv -f "$BIN.tmp" "$BIN"
  cp -a /opt/repo/. "$REPO_DIR/"
  rm -f "$REPO_DIR/.mana-suites-tag"
  printf '%s\n' "$IMG_SHA" > "$STAMP"
fi

export MANA_REPO="${MANA_REPO:-$REPO_DIR}"
export MANA_AUTO_UPDATE="${MANA_AUTO_UPDATE:-1}"

exec "$BIN" "$@"
