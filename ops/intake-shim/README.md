# Detached Upstream Intake Shim (M6)

This directory holds the self-contained Java shim used by Playmat's post-Java upstream intake pipeline
(`docs/rust/UpstreamIntake.md`, `.github/workflows/upstream-intake.yml`) once `Mage/`, `Mage.Sets/`, and
`Mage.Tests/` are retired from Playmat's own repository (GitHub issue `#647`).

The shim is dropped temporarily into an ephemeral `magefree/mage` checkout (for example `/tmp/upstream-mage`) so
Playmat can extract structured card/token `facts.json` (and optionally record shadow games) without keeping any
Java source modules in Playmat.

## Contents

- `mage/game/trace/DecisionLog.java`: records and replays player answers by stable object references.
- `mage/game/trace/StateFingerprint.java`: deterministic game-state fingerprint for shadow parity verification.
- `mage/game/trace/GameTrace.java`: attaches state fingerprints to priority/resolution/end trace points.
- `org/mage/test/serverside/trace/ShimJson.java`: self-contained Gson + UUID/short-id reference mapper with zero
  dependency on Playmat's `Mage.Server` (`JsonCodec` / `RustViews`).
- `org/mage/test/serverside/trace/CardFactsTest.java`: JUnit harness that instantiates the requested pool of cards
  and tokens and writes structured `facts.json` for `rust/tools/transpile.py`.
- `org/mage/test/serverside/trace/ShadowViews.java`: self-contained shadow view recorder backed by `ShimJson`.
- `org/mage/test/serverside/trace/RandomDriver.java`, `GameTraceTest.java`, `ShadowGamesTest.java`: optional
  shadow-game recording harness for `--mode full`.
- `apply-shim.sh`: copies the shim into an ephemeral upstream checkout.

## Usage

### 1. Export card/token facts (`--mode facts`, default)

No edits to upstream `Mage/` files are required for `CardFactsTest`:

```bash
git clone --no-tags https://github.com/magefree/mage.git /tmp/upstream-mage
python3 rust/tools/upstream_ledger.py scan \
  --upstream-dir /tmp/upstream-mage \
  --from "$(sed -n 's/^synced = "\(.*\)"/\1/p' rust/upstream/ledger.toml)" \
  --to HEAD
python3 rust/tools/upstream_ledger.py facts-pool /tmp/upstream-pool.txt

ops/intake-shim/apply-shim.sh /tmp/upstream-mage --mode facts

(cd /tmp/upstream-mage && \
  mvn -B -pl Mage,Mage.Sets,Mage.Tests -am test-compile -DskipTests && \
  mvn -B -pl Mage.Tests test -Dtest=CardFactsTest -Dsurefire.failIfNoSpecifiedTests=false \
    -Dxmage.cardFacts=/tmp/upstream-facts.json \
    -Dxmage.cardFacts.pool=/tmp/upstream-pool.txt)
```

### 2. Record shadow games against vanilla upstream (`--mode full`)

To also run `ShadowGamesTest` inside `/tmp/upstream-mage`:

```bash
ops/intake-shim/apply-shim.sh /tmp/upstream-mage --mode full
```

When running against a vanilla upstream `magefree/mage` checkout that does not yet have Playmat's tracing fields,
add these three minimal hooks inside `/tmp/upstream-mage` before running `ShadowGamesTest`:

1. `Mage/src/main/java/mage/game/GameOptions.java`: add `public transient mage.game.trace.GameTrace trace = null;`
   and `public transient mage.game.trace.DecisionLog decisions = null;` (and copy them in the copy constructor).
2. `Mage/src/main/java/mage/game/GameImpl.java`: add `protected void trace(String point)` delegating to
   `gameOptions.trace.record(this, point)` and call `trace(GameTrace.PRIORITY)`, `trace(GameTrace.RESOLVED)`, and
   `trace(GameTrace.END)`.
3. `Mage.Server.Plugins/Mage.Player.Human/src/mage/player/human/HumanPlayer.java`: check
   `game.getOptions().decisions` in `waitForResponse(Game)` for replay and recording.
