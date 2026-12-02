#!/usr/bin/env bash
set -euo pipefail

ROOT_DIR="$(cd "$(dirname "$0")/../.." && pwd)"
OUT_DIR="$ROOT_DIR/Mage.Web.Client/public/wasm"
mkdir -p "$OUT_DIR"

echo "Building playmat-browser-ai-wasm (wasm32-unknown-unknown +simd128)..."
(
  cd "$ROOT_DIR/rust"
  RUSTFLAGS="-C target-feature=+simd128" \
    cargo build --release -p playmat-browser-ai-wasm --target wasm32-unknown-unknown
)

cp "$ROOT_DIR/rust/target/wasm32-unknown-unknown/release/playmat_browser_ai_wasm.wasm" \
   "$OUT_DIR/playmat_browser_ai.wasm"

ls -lh "$OUT_DIR/playmat_browser_ai.wasm"
