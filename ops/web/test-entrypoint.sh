#!/bin/bash
# Tests the pure-Rust server-entrypoint.sh against a throwaway XMAGE_HOME and a stub playmat-gateway.
# Checks catalog installation, secret _FILE loading, strict set -eu validation paths, and exported env vars.
#   ops/web/test-entrypoint.sh
set -uo pipefail

here=$(cd "$(dirname "$0")" && pwd)
script=$here/server-entrypoint.sh
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
failed=0

fail() { echo "FAIL $*"; failed=$((failed + 1)); }
ok() { echo "ok   $*"; }

app=$work/app
bin=$work/bin
mkdir -p "$app/db" "$app/cards-db" "$app/cards-prebuilt" "$app/saved/replays" "$app/logs" "$bin"
echo "test-build-1" > "$app/.build-id"
printf 'sqlite-stub' > "$app/cards-prebuilt/catalog.sqlite"

cat > "$bin/playmat-gateway" <<'EOF'
#!/bin/sh
if [ -n "${CAPTURED_GATEWAY_ENV:-}" ]; then
  {
    echo "XMAGE_GATEWAY_JAVA_URL=${XMAGE_GATEWAY_JAVA_URL:-}"
    echo "XMAGE_GATEWAY_LISTEN=${XMAGE_GATEWAY_LISTEN:-}"
    echo "XMAGE_ROUTE_DEFAULT=${XMAGE_ROUTE_DEFAULT:-}"
    echo "XMAGE_ROUTE_CAREERPAYOUTS=${XMAGE_ROUTE_CAREERPAYOUTS:-}"
    echo "XMAGE_RUST_HOST=${XMAGE_RUST_HOST:-}"
    echo "XMAGE_PLATFORM_DB_DIR=${XMAGE_PLATFORM_DB_DIR:-}"
    echo "XMAGE_PLATFORM_CATALOG=${XMAGE_PLATFORM_CATALOG:-}"
    echo "XMAGE_CAREER_EXPORT=${XMAGE_CAREER_EXPORT:-<unset>}"
    echo "XMAGE_ADMIN_PASSWORD=${XMAGE_ADMIN_PASSWORD:-}"
  } > "$CAPTURED_GATEWAY_ENV"
fi
exit 0
EOF
chmod +x "$bin/playmat-gateway"

run_entry() {
  local label=$1
  shift
  local log=$work/$label.log
  rm -f "$log"
  env -i PATH="$bin:/usr/bin:/bin" XMAGE_HOME="$app" "$@" sh "$script" > "$log" 2>&1
}

# --- default standalone start installs catalog.sqlite and exports Rust env defaults
default_env=$work/default.env
secret_file=$work/admin.secret
printf '%s' 'file-secret-value' > "$secret_file"
if run_entry default \
  XMAGE_ADMIN_PASSWORD_FILE="$secret_file" \
  XMAGE_CAREER_EXPORT=/legacy/export \
  CAPTURED_GATEWAY_ENV="$default_env"; then
  if [ -f "$app/cards-db/catalog.sqlite" ] \
    && [ "$(cat "$app/cards-db/.build-id" 2>/dev/null)" = "test-build-1" ] \
    && grep -qx 'XMAGE_GATEWAY_JAVA_URL=none' "$default_env" \
    && grep -qx 'XMAGE_ROUTE_DEFAULT=rust' "$default_env" \
    && grep -qx 'XMAGE_ROUTE_CAREERPAYOUTS=rust' "$default_env" \
    && grep -qx 'XMAGE_RUST_HOST=on' "$default_env" \
    && grep -qx "XMAGE_PLATFORM_DB_DIR=$app/db" "$default_env" \
    && grep -qx "XMAGE_PLATFORM_CATALOG=$app/cards-db/catalog.sqlite" "$default_env" \
    && grep -qx 'XMAGE_CAREER_EXPORT=<unset>' "$default_env" \
    && grep -qx 'XMAGE_ADMIN_PASSWORD=file-secret-value' "$default_env"; then
    ok "default standalone start installs catalog, loads _FILE secret, and exports Rust env"
  else
    fail "default env mismatch: $(cat "$default_env" 2>/dev/null)"
  fi
else
  fail "default start failed: $(cat "$work/default.log")"
fi

# --- XMAGE_OIDC_ONLY=true with XMAGE_AUTH=true and required OIDC settings succeeds
oidc_env=$work/oidc.env
if run_entry oidc-ok \
  XMAGE_AUTH=true \
  XMAGE_OIDC_ONLY=true \
  XMAGE_OIDC_DISCOVERY=https://idp.example/.well-known/openid-configuration \
  XMAGE_OIDC_CLIENT_ID=playmat \
  XMAGE_OIDC_CLIENT_SECRET=secret \
  XMAGE_PUBLIC_URL=https://play.example.com \
  CAPTURED_GATEWAY_ENV="$oidc_env"; then
  ok "XMAGE_OIDC_ONLY=true starts cleanly with XMAGE_AUTH=true"
else
  fail "XMAGE_OIDC_ONLY=true failed: $(cat "$work/oidc-ok.log")"
fi

# --- XMAGE_OIDC_ONLY=true without XMAGE_AUTH=true fails loudly
if run_entry oidc-no-auth \
  XMAGE_OIDC_ONLY=true \
  XMAGE_OIDC_DISCOVERY=https://idp.example/.well-known/openid-configuration \
  XMAGE_OIDC_CLIENT_ID=playmat \
  XMAGE_OIDC_CLIENT_SECRET=secret \
  XMAGE_PUBLIC_URL=https://play.example.com; then
  fail "XMAGE_OIDC_ONLY=true without XMAGE_AUTH=true should fail"
else
  grep -q "XMAGE_OIDC_ONLY=true needs XMAGE_AUTH=true" "$work/oidc-no-auth.log" \
    && ok "XMAGE_OIDC_ONLY=true without XMAGE_AUTH=true rejected" \
    || fail "unexpected error: $(cat "$work/oidc-no-auth.log")"
fi

# --- XMAGE_ACCESS=allowlist without XMAGE_AUTH=true fails loudly
if run_entry allowlist-no-auth XMAGE_ACCESS=allowlist; then
  fail "XMAGE_ACCESS=allowlist without XMAGE_AUTH=true should fail"
else
  grep -q "XMAGE_ACCESS=allowlist needs XMAGE_AUTH=true" "$work/allowlist-no-auth.log" \
    && ok "XMAGE_ACCESS=allowlist without XMAGE_AUTH=true rejected" \
    || fail "unexpected error: $(cat "$work/allowlist-no-auth.log")"
fi

# --- invalid XMAGE_REPLAYS fails loudly
if run_entry bad-replays XMAGE_REPLAYS=nope; then
  fail "invalid XMAGE_REPLAYS should fail"
else
  grep -q "XMAGE_REPLAYS must be true or false" "$work/bad-replays.log" \
    && ok "invalid XMAGE_REPLAYS rejected" \
    || fail "unexpected error: $(cat "$work/bad-replays.log")"
fi

if command -v shellcheck > /dev/null; then
  shellcheck -S warning "$script" "$0" || fail "shellcheck"
fi
(( failed == 0 )) && echo "all passed" || { echo "$failed failed"; exit 1; }
