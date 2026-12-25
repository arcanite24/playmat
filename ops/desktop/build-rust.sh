#!/usr/bin/env bash
# Pure-Rust desktop app assembler (staged R3/M5 replacement for ops/desktop/build-app.sh).
# Zero JDK, zero Maven, zero JRE: bundles playmat-desktop, playmat-gateway, the built web client,
# data/career/, and a prebuilt catalog.sqlite v5 into <out-dir>/app/.
#
#   ops/desktop/build-rust.sh <version> <out-dir> [--scryfall <bulk.json>]
#
# Optional environment variables:
#   SKIP_BUILD=1              reuse existing rust/target/release/{playmat-desktop,playmat-gateway,playmat-catalog-build}
#   CATALOG_SQLITE=<path>     copy an existing catalog.sqlite instead of running playmat-catalog-build
#   SCRYFALL_BULK_URL=<url>   download Scryfall bulk JSON if --scryfall and CATALOG_SQLITE are unset
#   CARGO_TARGET=<triple>     optional cargo --target triple for cross builds
set -euo pipefail

VERSION=${1:?usage: build-rust.sh <version> <out-dir> [--scryfall <bulk.json>]}
OUT=${2:?usage: build-rust.sh <version> <out-dir> [--scryfall <bulk.json>]}
shift 2

SCRYFALL_JSON=""
while [ "$#" -gt 0 ]; do
  case "$1" in
    --scryfall)
      SCRYFALL_JSON=${2:?--scryfall requires a file path}
      shift 2
      ;;
    *)
      echo "unknown argument: $1" >&2
      exit 2
      ;;
  esac
done

ROOT=$(cd "$(dirname "$0")/../.." && pwd)
CLIENT_DIST=$ROOT/Mage.Web.Client/dist
[ -f "$CLIENT_DIST/index.html" ] || { echo "missing $CLIENT_DIST: run npm ci && npm run build in Mage.Web.Client first" >&2; exit 1; }

BIN_EXT=""
case "$(uname -s)" in
  MINGW*|MSYS*|CYGWIN*) BIN_EXT=".exe" ;;
esac
case "${CARGO_TARGET:-}" in
  *windows*) BIN_EXT=".exe" ;;
esac

TARGET_ARGS=()
REL_DIR="$ROOT/rust/target/release"
if [ -n "${CARGO_TARGET:-}" ]; then
  TARGET_ARGS=(--target "$CARGO_TARGET")
  REL_DIR="$ROOT/rust/target/$CARGO_TARGET/release"
fi

if [ "${SKIP_BUILD:-0}" != "1" ]; then
  echo "building playmat-desktop and playmat-gateway..."
  (
    cd "$ROOT/rust"
    cargo build --release --locked "${TARGET_ARGS[@]}" \
      -p playmat-desktop \
      -p playmat-gateway \
      --bin playmat-desktop \
      --bin playmat-gateway
  )
fi

DESKTOP_BIN="$REL_DIR/playmat-desktop$BIN_EXT"
GATEWAY_BIN="$REL_DIR/playmat-gateway$BIN_EXT"
[ -f "$DESKTOP_BIN" ] || { echo "missing $DESKTOP_BIN" >&2; exit 1; }
[ -f "$GATEWAY_BIN" ] || { echo "missing $GATEWAY_BIN" >&2; exit 1; }

rm -rf "$OUT"
mkdir -p "$OUT/app/bin" "$OUT/app/cards-prebuilt"

cp "$DESKTOP_BIN" "$OUT/app/bin/playmat-desktop$BIN_EXT"
cp "$GATEWAY_BIN" "$OUT/app/bin/playmat-gateway$BIN_EXT"
chmod +x "$OUT/app/bin/playmat-desktop$BIN_EXT" "$OUT/app/bin/playmat-gateway$BIN_EXT"

cp -R "$CLIENT_DIST" "$OUT/app/web"
cp -R "$ROOT/data/career" "$OUT/app/career-content"

if [ -n "${CATALOG_SQLITE:-}" ]; then
  [ -f "$CATALOG_SQLITE" ] || { echo "missing CATALOG_SQLITE=$CATALOG_SQLITE" >&2; exit 1; }
  cp "$CATALOG_SQLITE" "$OUT/app/cards-prebuilt/catalog.sqlite"
else
  # Build host playmat-catalog-build binary to generate catalog.sqlite v5.
  if [ "${SKIP_BUILD:-0}" != "1" ] || [ ! -f "$ROOT/rust/target/release/playmat-catalog-build$BIN_EXT" ]; then
    (
      cd "$ROOT/rust"
      cargo build --release --locked -p playmat-catalog-build --bin playmat-catalog-build
    )
  fi
  CATALOG_BIN="$ROOT/rust/target/release/playmat-catalog-build$BIN_EXT"
  TMP_SCRYFALL=""
  trap 'if [ -n "$TMP_SCRYFALL" ]; then rm -f "$TMP_SCRYFALL"; fi' EXIT
  CATALOG_ARGS=(
    --cards "$ROOT/rust/crates/playmat-engine/cards/cards.json"
    --data "$ROOT/data"
    --out "$OUT/app/cards-prebuilt/catalog.sqlite"
  )
  if [ -n "$SCRYFALL_JSON" ]; then
    CATALOG_ARGS=(--scryfall "$SCRYFALL_JSON" "${CATALOG_ARGS[@]}")
  elif [ -n "${SCRYFALL_BULK_URL:-}" ]; then
    TMP_SCRYFALL=$(mktemp /tmp/playmat-scryfall.XXXXXX.json)
    curl -fsSL -A "PlaymatDesktopBuild/1.0 (+https://github.com/arcanite24/playmat)" \
      "$SCRYFALL_BULK_URL" -o "$TMP_SCRYFALL"
    CATALOG_ARGS=(--scryfall "$TMP_SCRYFALL" "${CATALOG_ARGS[@]}")
  fi
  "$CATALOG_BIN" "${CATALOG_ARGS[@]}"
fi

BUILD_ID=$(date -u +%Y%m%dT%H%M%S%N)
printf '%s\n' "$VERSION" > "$OUT/app/VERSION"
printf '%s\n' "$BUILD_ID" > "$OUT/app/BUILD_ID"
cp "$ROOT/LICENSE.txt" "$OUT/app/LICENSE.txt"

# Convenience launcher shim at <out-dir>/playmat for portable archive use.
cat > "$OUT/playmat" <<'EOF'
#!/usr/bin/env sh
set -eu
HERE=$(CDPATH= cd -- "$(dirname -- "$0")" && pwd)
exec "$HERE/app/bin/playmat-desktop" "$@"
EOF
chmod +x "$OUT/playmat"

echo "pure-Rust desktop bundle $VERSION in $OUT/app ($(du -sh "$OUT/app" | cut -f1))"
