#!/usr/bin/env bash
# Applies Playmat's detached Java intake shim to an ephemeral upstream magefree/mage checkout.
#
# Usage:
#   ops/intake-shim/apply-shim.sh <upstream-mage-dir> [--mode facts|full] [--check]
#
# Modes:
#   facts (default): installs CardFactsTest + ShimJson + DecisionLog/StateFingerprint/GameTrace
#                    for exporting card/token facts.json with zero edits to upstream Mage/ files.
#   full:            also installs ShadowGamesTest, ShadowViews, RandomDriver, and GameTraceTest
#                    for recording shadow games against upstream XMage (checks whether GameOptions
#                    has the trace/decisions fields; see ops/intake-shim/README.md for the hook).
set -euo pipefail

if [ "$#" -lt 1 ]; then
  echo "usage: $0 <upstream-mage-dir> [--mode facts|full] [--check]" >&2
  exit 2
fi

TARGET=""
MODE="facts"
CHECK_ONLY="0"

while [ "$#" -gt 0 ]; do
  case "$1" in
    --mode)
      MODE=${2:?--mode requires facts or full}
      shift 2
      ;;
    --check)
      CHECK_ONLY="1"
      shift
      ;;
    -h|--help)
      sed -n '2,12p' "$0"
      exit 0
      ;;
    -*)
      echo "unknown option: $1" >&2
      exit 2
      ;;
    *)
      if [ -z "$TARGET" ]; then
        TARGET=$1
      else
        echo "unexpected positional argument: $1" >&2
        exit 2
      fi
      shift
      ;;
  esac
done

case "$MODE" in
  facts|full) ;;
  *) echo "invalid --mode '$MODE' (expected facts or full)" >&2; exit 2 ;;
esac

[ -n "$TARGET" ] || { echo "missing <upstream-mage-dir>" >&2; exit 2; }
[ -d "$TARGET/Mage/src/main/java" ] || { echo "not an XMage checkout: missing $TARGET/Mage/src/main/java" >&2; exit 1; }
[ -d "$TARGET/Mage.Tests/src/test/java" ] || { echo "not an XMage checkout: missing $TARGET/Mage.Tests/src/test/java" >&2; exit 1; }

SHIM_DIR=$(cd "$(dirname "$0")" && pwd)
MAGE_TRACE_DST="$TARGET/Mage/src/main/java/mage/game/trace"
TEST_TRACE_DST="$TARGET/Mage.Tests/src/test/java/org/mage/test/serverside/trace"

MAGE_FILES=(
  "DecisionLog.java"
  "StateFingerprint.java"
  "GameTrace.java"
)

TEST_FILES=(
  "ShimJson.java"
  "ShadowViews.java"
  "CardFactsTest.java"
)

if [ "$MODE" = "full" ]; then
  TEST_FILES+=(
    "RandomDriver.java"
    "GameTraceTest.java"
    "ShadowGamesTest.java"
  )
fi

if [ "$CHECK_ONLY" = "1" ]; then
  echo "dry-run check ($MODE mode) targeting $TARGET"
  for f in "${MAGE_FILES[@]}"; do
    [ -f "$SHIM_DIR/mage/game/trace/$f" ] || { echo "missing shim file $f" >&2; exit 1; }
    echo "  would install Mage/src/main/java/mage/game/trace/$f"
  done
  for f in "${TEST_FILES[@]}"; do
    [ -f "$SHIM_DIR/org/mage/test/serverside/trace/$f" ] || { echo "missing shim file $f" >&2; exit 1; }
    echo "  would install Mage.Tests/src/test/java/org/mage/test/serverside/trace/$f"
  done
  exit 0
fi

mkdir -p "$MAGE_TRACE_DST" "$TEST_TRACE_DST"

for f in "${MAGE_FILES[@]}"; do
  cp "$SHIM_DIR/mage/game/trace/$f" "$MAGE_TRACE_DST/$f"
done

for f in "${TEST_FILES[@]}"; do
  cp "$SHIM_DIR/org/mage/test/serverside/trace/$f" "$TEST_TRACE_DST/$f"
done

# Verify Gson is present on Mage.Tests classpath (upstream XMage includes it via parent/Mage.Tests pom.xml).
if ! grep -q "gson" "$TARGET/pom.xml" "$TARGET/Mage.Tests/pom.xml" 2>/dev/null; then
  echo "warning: com.google.code.gson:gson not found in $TARGET/pom.xml or Mage.Tests/pom.xml; add it before running mvn" >&2
fi

if [ "$MODE" = "full" ]; then
  if ! grep -q "GameTrace trace" "$TARGET/Mage/src/main/java/mage/game/GameOptions.java" 2>/dev/null; then
    echo "note: $TARGET/Mage/src/main/java/mage/game/GameOptions.java lacks trace/decisions fields." >&2
    echo "      See ops/intake-shim/README.md to wire the GameOptions/GameImpl/HumanPlayer hooks before running ShadowGamesTest." >&2
  fi
fi

echo "Applied intake shim ($MODE mode) into $TARGET"
echo "Next (export facts.json):"
echo "  (cd \"$TARGET\" && mvn -B -pl Mage,Mage.Sets,Mage.Tests -am test-compile -DskipTests && \\"
echo "   mvn -B -pl Mage.Tests test -Dtest=CardFactsTest -Dsurefire.failIfNoSpecifiedTests=false \\"
echo "     -Dxmage.cardFacts=/tmp/upstream-facts.json -Dxmage.cardFacts.pool=/tmp/upstream-pool.txt)"
