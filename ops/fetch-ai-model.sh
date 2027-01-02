#!/bin/sh
# Downloads and verifies the Mythic neural AI checkpoint into data/models/mythic.pmnet.
# Usage:
#   ./ops/fetch-ai-model.sh
#   AI_NET_URL=... AI_NET_SHA256=... ./ops/fetch-ai-model.sh
set -eu

SCRIPT_DIR=$(CDPATH='' cd -- "$(dirname -- "$0")" && pwd)
REPO_ROOT=$(CDPATH='' cd -- "$SCRIPT_DIR/.." && pwd)

AI_NET_URL=${AI_NET_URL:-https://huggingface.co/nerijs/playmat-ai-checkpoints/resolve/main/browser/grand-artificer-v1.q8_0.pmweb}
AI_NET_SHA256=${AI_NET_SHA256:-3fc5e2201428db6b2baf628c1e81db1839ff87fc81d91142a94165b36ffe1159}
OUT_PATH=${1:-"$REPO_ROOT/data/models/mythic.pmnet"}

sha256_of() {
  if command -v sha256sum >/dev/null 2>&1; then
    sha256sum "$1" | awk '{print $1}'
  elif command -v shasum >/dev/null 2>&1; then
    shasum -a 256 "$1" | awk '{print $1}'
  else
    echo "fetch-ai-model: neither sha256sum nor shasum found" >&2
    exit 1
  fi
}

if [ -f "$OUT_PATH" ]; then
  cur=$(sha256_of "$OUT_PATH")
  if [ "$cur" = "$AI_NET_SHA256" ]; then
    echo "fetch-ai-model: $OUT_PATH already present and verified ($cur)"
    exit 0
  fi
  echo "fetch-ai-model: existing $OUT_PATH has checksum $cur (expected $AI_NET_SHA256); re-downloading"
fi

mkdir -p "$(dirname -- "$OUT_PATH")"
tmp="$OUT_PATH.tmp.$$"
trap 'rm -f "$tmp"' EXIT

echo "fetch-ai-model: downloading $AI_NET_URL -> $OUT_PATH"
curl -fL --retry 3 --retry-delay 2 "$AI_NET_URL" -o "$tmp"

got=$(sha256_of "$tmp")
if [ -n "$AI_NET_SHA256" ] && [ "$got" != "$AI_NET_SHA256" ]; then
  echo "fetch-ai-model: checksum mismatch: got $got, expected $AI_NET_SHA256" >&2
  exit 1
fi

mv "$tmp" "$OUT_PATH"
trap - EXIT
echo "fetch-ai-model: verified $OUT_PATH ($got)"
