# Post-Java Upstream Intake (M6)

Once Playmat retires its in-tree Java modules (`Mage/`, `Mage.Sets/`, `Mage.Server/`, `Mage.Tests/`, tracked in
GitHub issue `#647`), Playmat no longer merges `magefree/mage` into its git history. Instead, Playmat separates
two concerns:

1. **Card catalog and format data** (printings, sets, boosters, legality, Commander brackets, cubes): driven
   directly from Scryfall bulk JSON plus Playmat's declarative `data/{formats,boosters,cubes}` files via
   `playmat-catalog-build` and `.github/workflows/catalog-sync.yml`.
2. **New card mechanics and rules bug fixes**: ingested on demand from an ephemeral checkout of `magefree/mage`
   via `.github/workflows/upstream-intake.yml` and `rust/tools/upstream_ledger.py --upstream-dir`.

## Architecture

```
magefree/mage (ephemeral /tmp/upstream-mage)
   |
   +--> 1. upstream_ledger.py scan --upstream-dir /tmp/upstream-mage
   |         writes rust/upstream/ledger.toml (changed/new cards + engine files)
   |
   +--> 2. 3-file Java facts shim (run inside /tmp/upstream-mage only)
   |         emits /tmp/upstream-facts.json (card/token oracle facts for changed cards)
   |
   +--> 3. transpile.py --upstream-dir /tmp/upstream-mage --facts /tmp/upstream-facts.json
   |         updates rust/crates/playmat-engine/cards/cards.json
   |
   +--> 4. Draft PR against Playmat master
             reviewed by a maintainer + Rust CI (cargo fmt, clippy, engine & shadow tests)
```

No Java source trees are committed back into Playmat. The ephemeral upstream checkout lives only in `/tmp` during
the workflow or local intake run.

## The 3-File Java Facts Shim

When translating new or changed Java card classes from an ephemeral `magefree/mage` checkout, `transpile.py` needs
the structured card and token facts (mana costs, types, subtypes, P/T, loyalty, abilities, token definitions) that
`Mage.Tests` `CardFactsTest` previously exported from in-tree Java.

Post-Java, that extraction needs only a minimal 3-file shim dropped temporarily into `/tmp/upstream-mage`:

1. `CardFactsExportTest.java`: instantiates the requested pool of `mage.cards.*` classes and tokens from
   `/tmp/upstream-mage/Mage.Sets` and serializes their structured facts to JSON (`facts.json`).
2. `FactsPoolLoader.java`: reads the newline-delimited card list produced by `upstream_ledger.py facts-pool`.
3. `pom-facts-profile.xml` (or Maven `-Dtest=CardFactsExportTest` invocation): compiles only `Mage` and
   `Mage.Sets` in the ephemeral checkout without building `Mage.Client`, `Mage.Server`, or `Mage.Verify`.

Because the shim runs purely inside `/tmp/upstream-mage`, Playmat's own repository stays 100% Rust + TypeScript +
declarative `data/`.

## Local Intake Runbook

### 1. Scan upstream changes into the ledger

```bash
git clone --no-tags https://github.com/magefree/mage.git /tmp/upstream-mage
SYNCED=$(sed -n 's/^synced = "\(.*\)"/\1/p' rust/upstream/ledger.toml)
python3 rust/tools/upstream_ledger.py scan \
  --upstream-dir /tmp/upstream-mage \
  --from "$SYNCED" \
  --to HEAD
```

Inspect `rust/upstream/ledger.toml` for:
- `scope = "verified"`: cards already verified in Playmat whose upstream Java implementation changed.
- `kind = "new card"`: newly printed cards to add to `cards.json` (or hand-written Rust handlers under
  `rust/crates/playmat-engine/src/cards/`).
- `kind = "engine"`: shared rules fixes in upstream `Mage/` to port manually into `playmat-engine/src/rules.rs` or
  `card_statics.rs`.

### 2. Refresh card catalog and format data

Format bans, rotations, booster layouts, and cubes live declaratively in `data/`:

- `data/formats/*.toml`: per-format deck rules, banlists, restricted lists, rarities, and `brackets.toml`.
- `data/boosters/*.toml`: expansion set release dates, set types, rotation flags, and booster slot ratios.
- `data/cubes/*.json`: registered draft cube card lists.

To rebuild `catalog.sqlite` v5 locally against fresh Scryfall bulk JSON:

```bash
cargo run --release --locked -p playmat-catalog-build -- \
  --scryfall /path/to/default-cards.json \
  --cards rust/crates/playmat-engine/cards/cards.json \
  --data data \
  --out catalog.sqlite
```

### 3. Run automated intake via GitHub Actions

Trigger `.github/workflows/upstream-intake.yml` manually via `workflow_dispatch`:
- Leave `open_pr = false` for a read-only summary in the workflow run output.
- Set `open_pr = true` to open a draft PR updating `rust/upstream/ledger.toml`.
- Optionally pass `from_sha` and `to_ref` to scan a specific upstream commit range.

Trigger `.github/workflows/catalog-sync.yml` manually (or rely on its weekly Monday schedule) to build and verify a
fresh `catalog.sqlite.gz` artifact from Scryfall bulk data.

## Relationship to Existing `docs/rust/Upstream.md`

`docs/rust/Upstream.md` documents the transitional in-tree workflow used while `Mage/` and `Mage.Sets/` remain in
this repository (through Milestone M4). Once Milestone M5 removes the remaining Java modules, this document and
`.github/workflows/upstream-intake.yml` replace `.github/workflows/upstream-ledger.yml`.
