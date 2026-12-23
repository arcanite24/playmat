#!/usr/bin/env bash
# Runs locally (or on GCP Spot with --remote) what CI would run for the files this branch changes.
# The pre-push hook (.githooks/pre-push) calls it; you can also run it by hand.
#
#   ops/ci/check.sh                 check the files changed since the branch left master (plus uncommitted ones)
#   ops/ci/check.sh --remote        offload checks to the auto-stopping GCP Spot VM (ops/ci/gcp-verify.sh)
#   ops/ci/check.sh --serial        run independent areas one after another instead of in parallel
#   ops/ci/check.sh --java-tests    also run the Java tests of the changed modules and their dependents
#   ops/ci/check.sh --web-build     also run the web client's vite build and bundle-size check
#   ops/ci/check.sh --e2e           also run the web client's Playwright specs (implies --web-build)
#   ops/ci/check.sh --full          all of the above
#   ops/ci/check.sh --all           check every area, whatever changed
#   ops/ci/check.sh --list          only print what would run
#   ops/ci/check.sh --base <ref>    compare against <ref> instead of fork/master (origin/master, master)
#
# What runs, by changed path (matching .github/workflows):
#   rust/**                     cargo fmt --all --check; cargo clippy (scoped when playmat-engine/protocol are
#                               untouched, --workspace otherwise); cargo nextest run (cargo test fallback)
#   Mage.Web.Client/**          npm run verify (typecheck, lint --cache, test:a11y, test:unit in parallel),
#                               plus build:vite and size when --web-build is set
#   Java sources or pom.xml     mvn -o -T 1C test-compile of the changed modules and what they need
#   .github/workflows/*.yml     actionlint on the changed workflows, when installed
#
# Exits non-zero when a check fails. To push anyway: git push --no-verify
set -uo pipefail

# Check for --remote early and forward all other args directly to ops/ci/gcp-verify.sh.
REMOTE=0
REMOTE_ARGS=()
for arg in "$@"; do
  if [ "$arg" = "--remote" ]; then
    REMOTE=1
  else
    REMOTE_ARGS+=("$arg")
  fi
done

ROOT=$(git rev-parse --show-toplevel 2>/dev/null) || ROOT=$(pwd)
if [ "$REMOTE" = 1 ]; then
  exec "$ROOT/ops/ci/gcp-verify.sh" ${REMOTE_ARGS[@]+"${REMOTE_ARGS[@]}"}
fi

cd "$ROOT" || exit 2

JAVA_TESTS=0 WEB_BUILD=0 E2E=0 ALL=0 LIST=0 SERIAL=0 BASE="" REV="" FROM_HOOK=0
while [ $# -gt 0 ]; do
  case "$1" in
    --java-tests) JAVA_TESTS=1 ;;
    --web-build) WEB_BUILD=1 ;;
    --e2e) E2E=1; WEB_BUILD=1 ;;
    --full) JAVA_TESTS=1; WEB_BUILD=1; E2E=1 ;;
    --all) ALL=1 ;;
    --serial) SERIAL=1 ;;
    --list) LIST=1 ;;
    --base) BASE=${2:?--base needs a ref}; shift ;;
    # the commit to check (the hook passes the one being pushed); only committed changes count then
    --rev) REV=${2:?--rev needs a commit}; shift ;;
    --hook) FROM_HOOK=1 ;;
    -h|--help) sed -n '2,24p' "$0" | sed 's/^# \{0,1\}//'; exit 0 ;;
    *) echo "check.sh: unknown option $1 (see --help)" >&2; exit 2 ;;
  esac
  shift
done

if [ -t 1 ]; then
  BOLD=$'\033[1m' RED=$'\033[31m' GREEN=$'\033[32m' YELLOW=$'\033[33m' DIM=$'\033[2m' RESET=$'\033[0m'
else
  BOLD="" RED="" GREEN="" YELLOW="" DIM="" RESET=""
fi
say() { printf '%s\n' "$*"; }
note() { printf '%s%s%s\n' "$DIM" "$*" "$RESET"; }

# ---- what changed --------------------------------------------------------------------------------------------------
CHANGED=""
BASE_DESC=""
if [ "$ALL" = 1 ]; then
  BASE_DESC="all areas"
elif [ -n "${PLAYMAT_CHANGED_FILES:-}" ] && [ -f "$PLAYMAT_CHANGED_FILES" ]; then
  CHANGED=$(sed '/^$/d' "$PLAYMAT_CHANGED_FILES" | sort -u)
  BASE_DESC="changed file list"
else
  if [ -z "$BASE" ]; then
    for candidate in fork/master origin/master master; do
      if git rev-parse --verify -q "$candidate^{commit}" >/dev/null; then BASE=$candidate; break; fi
    done
  fi
  [ -n "$BASE" ] || { echo "check.sh: no fork/master, origin/master or master to compare with; pass --base <ref>" >&2; exit 2; }
  TARGET=${REV:-HEAD}
  MERGE_BASE=$(git merge-base "$BASE" "$TARGET" 2>/dev/null) || { echo "check.sh: $BASE and $TARGET share no history" >&2; exit 2; }

  CHANGED=$(git diff --name-only "$MERGE_BASE" "$TARGET")
  if [ -z "$REV" ]; then
    # by hand: count uncommitted and untracked files too, they are what the checks see
    CHANGED=$(printf '%s\n%s\n%s\n' "$CHANGED" "$(git diff --name-only HEAD)" "$(git ls-files --others --exclude-standard)")
  fi
  CHANGED=$(printf '%s\n' "$CHANGED" | sed '/^$/d' | sort -u)
  BASE_DESC="vs $BASE at $(git rev-parse --short "$MERGE_BASE")"
fi

has() { printf '%s\n' "$CHANGED" | grep -Eq "$1"; }

DO_RUST=0 DO_WEB=0 DO_JAVA=0 DO_WORKFLOWS=0
if [ "$ALL" = 1 ]; then
  DO_RUST=1 DO_WEB=1 DO_JAVA=1 DO_WORKFLOWS=1
else
  # the same paths as rust.yml and web-client.yml
  has '^(rust/|Mage\.Web\.Client/src/core/rpc/__fixtures__/gameStatePatches\.json$|\.github/workflows/rust\.yml$)' && DO_RUST=1
  has '^(Mage\.Web\.Client/|\.github/workflows/web-client\.yml$)' && DO_WEB=1
  # Java: sources, resources and poms of the Maven modules (not Mage.Web.Client, and not e.g. Mage.Server/career-src)
  has '^(pom\.xml$|\.travis/|Mage[^/]*/(.*/)?(pom\.xml$|src/))' && DO_JAVA=1
  has '^\.github/workflows/' && DO_WORKFLOWS=1
fi

# ---- Rust crate scoping --------------------------------------------------------------------------------------------
# When only leaf crates change (not playmat-engine, playmat-protocol, Cargo.toml, Cargo.lock, fixtures, or rust.yml),
# scope clippy and nextest to the changed crates plus their reverse dependents.
add_unique_word() {
  local list="$1" word="$2"
  case " $list " in
    *" $word "*) printf '%s' "$list" ;;
    *) printf '%s' "${list:+$list }$word" ;;
  esac
}

RUST_FULL=1
RUST_CLIPPY_ARGS="--workspace --all-targets"
RUST_TEST_ARGS="--workspace --exclude playmat-worker"
RUST_SCOPE_LABEL="workspace"

if [ "$DO_RUST" = 1 ] && [ "$ALL" = 0 ]; then
  RUST_FULL=0
  RUST_SCOPED_CRATES=""
  while IFS= read -r file; do
    case "$file" in
      rust/crates/*/*)
        crate=$(printf '%s' "$file" | cut -d/ -f3)
        case "$crate" in
          playmat-engine|playmat-protocol)
            RUST_FULL=1; break ;;
          playmat-statediff)
            for c in playmat-statediff playmat-gateway; do RUST_SCOPED_CRATES=$(add_unique_word "$RUST_SCOPED_CRATES" "$c"); done ;;
          playmat-platform)
            for c in playmat-platform playmat-gateway; do RUST_SCOPED_CRATES=$(add_unique_word "$RUST_SCOPED_CRATES" "$c"); done ;;
          playmat-gateway)
            RUST_SCOPED_CRATES=$(add_unique_word "$RUST_SCOPED_CRATES" "playmat-gateway") ;;
          playmat-host)
            for c in playmat-host playmat-gateway; do RUST_SCOPED_CRATES=$(add_unique_word "$RUST_SCOPED_CRATES" "$c"); done ;;
          playmat-ai)
            for c in playmat-ai playmat-host playmat-gateway playmat-worker; do RUST_SCOPED_CRATES=$(add_unique_word "$RUST_SCOPED_CRATES" "$c"); done ;;
          playmat-infer)
            for c in playmat-infer playmat-ai playmat-host playmat-gateway playmat-worker; do RUST_SCOPED_CRATES=$(add_unique_word "$RUST_SCOPED_CRATES" "$c"); done ;;
          playmat-swarm-proto)
            for c in playmat-swarm-proto playmat-swarm playmat-worker; do RUST_SCOPED_CRATES=$(add_unique_word "$RUST_SCOPED_CRATES" "$c"); done ;;
          playmat-swarm)
            RUST_SCOPED_CRATES=$(add_unique_word "$RUST_SCOPED_CRATES" "playmat-swarm") ;;
          playmat-worker)
            RUST_SCOPED_CRATES=$(add_unique_word "$RUST_SCOPED_CRATES" "playmat-worker") ;;
          playmat-worker-wasm)
            RUST_SCOPED_CRATES=$(add_unique_word "$RUST_SCOPED_CRATES" "playmat-worker-wasm") ;;
          playmat-browser-ai-wasm)
            RUST_SCOPED_CRATES=$(add_unique_word "$RUST_SCOPED_CRATES" "playmat-browser-ai-wasm") ;;
          *)
            RUST_FULL=1; break ;;
        esac
        ;;
      rust/*|Mage.Web.Client/src/core/rpc/__fixtures__/gameStatePatches.json|.github/workflows/rust.yml)
        RUST_FULL=1; break ;;
    esac
  done <<EOF
$CHANGED
EOF

  if [ "$RUST_FULL" = 0 ] && [ -n "$RUST_SCOPED_CRATES" ]; then
    CLIPPY_P=""
    TEST_P=""
    for c in $RUST_SCOPED_CRATES; do
      CLIPPY_P="${CLIPPY_P:+$CLIPPY_P }-p $c"
      if [ "$c" != "playmat-worker" ]; then
        TEST_P="${TEST_P:+$TEST_P }-p $c"
      fi
    done
    RUST_CLIPPY_ARGS="$CLIPPY_P --all-targets"
    RUST_TEST_ARGS="$TEST_P"
    RUST_SCOPE_LABEL="$RUST_SCOPED_CRATES"
  else
    RUST_FULL=1
  fi
fi

# ---- Maven modules -------------------------------------------------------------------------------------------------
JAVA_MODULES=""
if [ "$DO_JAVA" = 1 ] && [ "$ALL" = 0 ]; then
  while IFS= read -r file; do
    case "$file" in
      pom.xml|.travis/*) JAVA_MODULES="*"; break ;;
      Mage.Web.Client/*) continue ;;
      Mage*/*) ;;
      *) continue ;;
    esac
    case "$file" in */pom.xml|*/src/*) ;; *) continue ;; esac
    dir=$(dirname "$file")
    while [ "$dir" != "." ] && [ ! -f "$dir/pom.xml" ]; do dir=$(dirname "$dir"); done
    [ "$dir" = "." ] && { JAVA_MODULES="*"; break; }
    case ",$JAVA_MODULES," in *",$dir,"*) ;; *) JAVA_MODULES=${JAVA_MODULES:+$JAVA_MODULES,}$dir ;; esac
  done <<EOF
$CHANGED
EOF
  [ -z "$JAVA_MODULES" ] && DO_JAVA=0
elif [ "$DO_JAVA" = 1 ]; then
  JAVA_MODULES="*"
fi

if [ "$ALL" = 1 ]; then
  say "${BOLD}Playmat checks${RESET} ${DIM}($BASE_DESC)${RESET}"
else
  COUNT=$(printf '%s\n' "$CHANGED" | sed '/^$/d' | wc -l | tr -d ' ')
  say "${BOLD}Playmat checks${RESET} ${DIM}($COUNT files changed, $BASE_DESC)${RESET}"
fi

AREA_COUNT=$((DO_RUST + DO_WEB + DO_JAVA + DO_WORKFLOWS))
if [ "$AREA_COUNT" = 0 ]; then
  say "Nothing CI checks changed (Rust, web client, Java, workflows): skipping."
  exit 0
fi

if [ -z "${PLAYMAT_CHANGED_FILES:-}" ] && { [ -z "$REV" ] || [ "$(git rev-parse "$REV" 2>/dev/null)" = "$(git rev-parse HEAD 2>/dev/null)" ]; }; then
  if [ -n "$(git status --porcelain --untracked-files=no 2>/dev/null)" ] && [ "$FROM_HOOK" = 1 ]; then
    say "${YELLOW}Note: uncommitted changes; the checks run on the working tree, not only on what you push.${RESET}"
  fi
fi

# ---- the steps -----------------------------------------------------------------------------------------------------
STEPS=()        # "area|label|dir|command"
step() { STEPS+=("$1|$2|$3|$4"); }

if [ "$DO_RUST" = 1 ]; then
  step rust "cargo fmt --check" rust "cargo fmt --all --check"
  step rust "cargo clippy ($RUST_SCOPE_LABEL)" rust "cargo clippy $RUST_CLIPPY_ARGS --locked -- -D warnings"
  if [ -n "$RUST_TEST_ARGS" ]; then
    if cargo nextest --version >/dev/null 2>&1; then
      step rust "cargo nextest ($RUST_SCOPE_LABEL)" rust "cargo nextest run $RUST_TEST_ARGS --locked --no-fail-fast"
    else
      step rust "cargo test ($RUST_SCOPE_LABEL)" rust "cargo test $RUST_TEST_ARGS --locked"
    fi
  fi
  if [ "$RUST_FULL" = 0 ]; then
    case " $RUST_SCOPED_CRATES " in
      *" playmat-worker "*)
        if cargo nextest --version >/dev/null 2>&1; then
          step rust "cargo nextest (playmat-worker strict)" rust "cargo nextest run -p playmat-worker --lib --bins --features playmat-ai/strict --locked --no-fail-fast"
        else
          step rust "cargo test (playmat-worker strict)" rust "cargo test -p playmat-worker --lib --bins --features playmat-ai/strict --locked"
        fi
        ;;
    esac
  fi
fi
if [ "$DO_WEB" = 1 ]; then
  step web "npm ci (if needed)" Mage.Web.Client "__npm_ci_if_needed"
  if [ "$WEB_BUILD" = 1 ]; then
    step web "verify (parallel + build + size)" Mage.Web.Client "npm run verify -- --build"
  else
    step web "verify (parallel)" Mage.Web.Client "npm run verify"
  fi
  [ "$E2E" = 1 ] && step web "Playwright e2e" Mage.Web.Client "npm run test:e2e:ci"
fi
if [ "$DO_JAVA" = 1 ]; then
  if [ "$JAVA_MODULES" = "*" ]; then PL=""; else PL="-pl $JAVA_MODULES -am"; fi
  step java "compile${PL:+ ($JAVA_MODULES)}" . "__mvn -q -T 1C ${PL:+$PL }test-compile"
  if [ "$JAVA_TESTS" = 1 ]; then
    [ -n "$PL" ] && PL="-pl $JAVA_MODULES -am -amd"
    step java "tests" . "__mvn -B -T 1C ${PL:+$PL }test -Dxmage.dataCollectors.printGameLogs=false -Dlog4j.configuration=file:$ROOT/.travis/log4j.properties"
  fi
fi
if [ "$DO_WORKFLOWS" = 1 ]; then
  if command -v actionlint >/dev/null 2>&1; then
    if [ "$ALL" = 1 ]; then
      WORKFLOWS=".github/workflows/*.yml"
    else
      WORKFLOWS=$(printf '%s\n' "$CHANGED" | grep -E '^\.github/workflows/.*\.ya?ml$' | while read -r f; do [ -f "$f" ] && printf '%s ' "$f"; done)
    fi
    [ -n "$WORKFLOWS" ] && step workflows "actionlint" . "actionlint -shellcheck= $WORKFLOWS"
  else
    note "workflows changed, but actionlint isn't installed (brew install actionlint): not linted"
  fi
fi

if [ "$LIST" = 1 ]; then
  for s in "${STEPS[@]}"; do
    IFS='|' read -r area label dir cmd <<<"$s"
    cmd=${cmd/__npm_ci_if_needed/npm ci   # only when node_modules is missing or older than package-lock.json}
    cmd=${cmd/__mvn/mvn -o}
    say "  [$area] $label: ${DIM}(cd $dir && $cmd)${RESET}"
  done
  exit 0
fi

npm_ci_if_needed() {
  if [ ! -f node_modules/.package-lock.json ] || [ package-lock.json -nt node_modules/.package-lock.json ]; then
    npm ci --no-audit --no-fund
  else
    echo "node_modules is up to date"
  fi
}

# offline first (fast, no network); online again when the local repository lacks something
mvn_offline_first() {
  local log
  log=$(mktemp "${TMPDIR:-/tmp}/playmat-check-mvn.XXXXXX")
  mvn -o "$@" 2>&1 | tee "$log"
  local status=${PIPESTATUS[0]}
  if [ "$status" != 0 ] && grep -Eq 'offline mode|has not been downloaded|Cannot access .* in offline' "$log"; then
    echo "(missing from the local Maven repository: retrying online)"
    mvn "$@"
    status=$?
  fi
  rm -f "$log"
  return "$status"
}

run_area() {
  local target_area="$1"
  local result_file="$2"
  local broken_area=""
  : > "$result_file"
  for s in "${STEPS[@]}"; do
    IFS='|' read -r area label dir cmd <<<"$s"
    [ "$area" = "$target_area" ] || continue
    if [ "$area" = "$broken_area" ]; then
      printf 'SKIP|%s|%s|0|\n' "$area" "$label" >> "$result_file"
      continue
    fi
    say ""
    say "${BOLD}==> [$area] $label${RESET} ${DIM}($dir)${RESET}"
    local start status secs rerun
    start=$(date +%s)
    case "$cmd" in
      __npm_ci_if_needed) (cd "$dir" && npm_ci_if_needed) </dev/null ;;
      __mvn*) (cd "$dir" && eval "mvn_offline_first ${cmd#__mvn }") </dev/null ;;
      *) (cd "$dir" && eval "$cmd") </dev/null ;;
    esac
    status=$?
    secs=$(( $(date +%s) - start ))
    if [ "$status" = 0 ]; then
      printf 'OK|%s|%s|%s|\n' "$area" "$label" "$secs" >> "$result_file"
    else
      rerun=${cmd/__mvn/mvn -o}
      rerun=${rerun/__npm_ci_if_needed/npm ci}
      printf 'FAIL|%s|%s|%s|(cd %s && %s)\n' "$area" "$label" "$secs" "$dir" "$rerun" >> "$result_file"
      [ "$cmd" = __npm_ci_if_needed ] && broken_area=$area
    fi
  done
}

# Collect unique active areas in order.
ACTIVE_AREAS=()
for candidate in rust web java workflows; do
  for s in "${STEPS[@]}"; do
    IFS='|' read -r area _ _ _ <<<"$s"
    if [ "$area" = "$candidate" ]; then
      ACTIVE_AREAS+=("$candidate")
      break
    fi
  done
done

WORK_DIR=$(mktemp -d "${TMPDIR:-/tmp}/playmat-check.XXXXXX")
trap 'rm -rf "$WORK_DIR"' EXIT

WALL_START=$(date +%s)
if [ "$SERIAL" = 1 ] || [ "${#ACTIVE_AREAS[@]}" -le 1 ]; then
  for a in "${ACTIVE_AREAS[@]}"; do
    run_area "$a" "$WORK_DIR/$a.res"
  done
else
  note "Running ${#ACTIVE_AREAS[@]} areas in parallel: ${ACTIVE_AREAS[*]}"
  PIDS=()
  for a in "${ACTIVE_AREAS[@]}"; do
    run_area "$a" "$WORK_DIR/$a.res" > "$WORK_DIR/$a.log" 2>&1 &
    PIDS+=("$!")
  done
  for pid in "${PIDS[@]}"; do
    wait "$pid"
  done
  for a in "${ACTIVE_AREAS[@]}"; do
    cat "$WORK_DIR/$a.log"
  done
fi
WALL_SECS=$(( $(date +%s) - WALL_START ))

FAILED=() RESULTS=()
for a in "${ACTIVE_AREAS[@]}"; do
  [ -f "$WORK_DIR/$a.res" ] || continue
  while IFS='|' read -r kind area label secs rerun; do
    case "$kind" in
      OK) RESULTS+=("${GREEN}ok  ${RESET} [$area] $label ${DIM}${secs}s${RESET}") ;;
      SKIP) RESULTS+=("${YELLOW}skip${RESET} [$area] $label ${DIM}(npm ci failed)${RESET}") ;;
      FAIL)
        RESULTS+=("${RED}FAIL${RESET} [$area] $label ${DIM}${secs}s${RESET}")
        FAILED+=("[$area] $label: $rerun")
        ;;
    esac
  done < "$WORK_DIR/$a.res"
done

say ""
say "${BOLD}Summary${RESET} ${DIM}(wall ${WALL_SECS}s)${RESET}"
for r in "${RESULTS[@]}"; do say "  $r"; done
if [ ${#FAILED[@]} -gt 0 ]; then
  say ""
  say "${RED}${BOLD}${#FAILED[@]} check(s) failed${RESET}; CI would fail the same way. Rerun one with:"
  for f in "${FAILED[@]}"; do say "  $f"; done
  [ "$FROM_HOOK" = 1 ] && say "To push anyway: ${BOLD}git push --no-verify${RESET}"
  exit 1
fi
say "${GREEN}All checks passed.${RESET}"
