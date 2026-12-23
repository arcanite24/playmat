# Verification Optimization & GCP Spot Offload Plan

Date: 2026-12-23
Target repo: `arcanite24/playmat`
Local reference machine: `minivac` (Apple M4 Pro, 12 cores: 8P + 4E, 24 GB RAM, `/Volumes/Cosos` external USB APFS SSD)
GCP project: `multivac-club` (`919654942363`, ~\$100/month free credits)

## 1. Goal & Baseline Measurements

Eliminate redundant local compilation, cut cross-stack verification time, reclaim ~200 GB of local SSD space, and offload heavy verification and builds to auto-stopping GCP Spot VMs while staying well inside the ~\$100/month GCP credit budget.

### Baseline timings (measured 2026-12-23 on `minivac`)

| Area | Command / Scope | Wall Time | Breakdown |
| :--- | :--- | :--- | :--- |
| Java | `mvn -B -T 2 -pl Mage.Server -am test -Dtest=SoloFoundationsTest,WebClientApiDocsTest` | **8.4s** | Not a bottleneck |
| Web Client | `typecheck && lint && test:unit && test:a11y && build` | **1m 34s** | `vite build` 7.7s; rest is serial `tsc -b` (run twice), `eslint`, and 233 Vitest files in `happy-dom` |
| Rust | `cargo test` + `cargo check` + `cargo clippy` | **3m 14s** | Tests took **0.01s**; pure compile: 60s `cargo test` (`opt-level = 1`), 1m 25s redundant `cargo check`, 48s `cargo clippy` |

### Disk & Storage Baseline (`minivac`)

- `/` (internal boot NVMe): **66 GB free** (21% used)
- `/Volumes/Cosos` (external USB APFS SSD): **152 GB free** (84% used)
- `rust/target`: **229 GB** total
  - `target/debug/build`: **186 GB** (**156 GB** across 95 stale `playmat-engine` hash dirs from Nov/Dec, **18 GB** in `playmat-ai`)
  - `target/debug/incremental`: **22 GB**
  - `target/release`: **11 GB**
  - `target/shadow`: **4.8 GB**
  - `target/wasm32-unknown-unknown`: **3.5 GB**

### Root Causes

1. **`playmat-engine` monolith:** `src/rules.rs` is 38,023 lines and `src/cards/` holds 6,267 `.rs` files in a single crate. Front-end work in `rustc` (parsing, macro expansion, type/borrow checking) is largely single-threaded per crate and blocks all downstream crates (`playmat-ai`, `playmat-host`, `playmat-gateway`, `playmat-worker`, `playmat-worker-wasm`, `playmat-browser-ai-wasm`).
2. **Full DWARF debug info locally:** `.github/workflows/rust.yml` already sets `CARGO_PROFILE_DEV_DEBUG=line-tables-only` and `CARGO_PROFILE_TEST_DEBUG=line-tables-only`, while local builds emit full DWARF symbols across all 6,267 card files.
3. **Unnecessary `build.rs` invalidations:** `rust/crates/playmat-engine/build.rs` emits 6,267 individual `cargo:rerun-if-changed=<file>` directives even though it only reads filenames. Editing any card file body forces `build.rs` to rerun and rewrite `OUT_DIR/card_handlers.rs` with identical contents.
4. **Redundant compile passes:** Running `cargo check --tests` before `cargo clippy --tests` compiles `playmat-engine` twice because `clippy` uses a different driver and cannot reuse `check` artifacts. In `Mage.Web.Client/package.json`, `build` runs `tsc -b && vite build`, duplicating `npm run typecheck`.
5. **External USB SSD latency & serial orchestration:** `rust/target` (229 GB) churns thousands of small `.o`/`.rmeta` files over USB, and `ops/ci/check.sh` runs Rust, Web, and Java serially.
6. **16 GB GitHub runner ceiling:** `playmat-engine` OOMs standard GitHub runners at `opt-level = 3`, requiring `opt-level = 1` and `CARGO_BUILD_JOBS=2` in `ops/web/Dockerfile.web`.

---

## 2. Track 1: Zero-Risk Build & Verification Hygiene

These changes improve both local runs and GCP/CI runs immediately.

1. **`rust/Cargo.toml` debug info default**
   - Set `debug = "line-tables-only"` under `[profile.dev]` and `[profile.test]`, matching `.github/workflows/rust.yml`.
   - Keeps exact file and line backtraces while slashing `.o`/`.rlib` size, link time, and disk I/O. Full symbols remain opt-in via `CARGO_PROFILE_DEV_DEBUG=full`.

2. **`rust/.cargo/config.toml` fast Linux linker**
   - Configure `mold` (preferred) or `lld` for `target.x86_64-unknown-linux-gnu` so test binaries and gateway builds on GCP Spot / Linux CI link 3 to 5x faster than GNU `ld`.

3. **`rust/crates/playmat-engine/build.rs` directory-only watch**
   - Remove per-file `cargo:rerun-if-changed=<file>` lines; emit `cargo:rerun-if-changed` only for `src/cards` and its subdirectories so edits to existing card bodies do not trigger `build.rs`.
   - Read the existing `OUT_DIR/card_handlers.rs` and skip rewriting it when the generated string is byte-for-byte identical.

4. **`Mage.Web.Client/package.json`, `.gitignore`, and `.github/workflows/web-client.yml`**
   - Add `"build:vite": "vite build"` so `web-client.yml` and local verification run `typecheck` once instead of running `tsc -b` again inside `npm run build`.
   - Add `--cache` to `"lint": "eslint . --max-warnings 0 --cache"` and add `.eslintcache` to `.gitignore` so unchanged files re-lint in 1 to 2 seconds.
   - Confirm `tsconfig*.json` keeps `.tsbuildinfo` incremental checking warm.
   - Add a `"verify"` script that runs `typecheck`, `lint`, `test:a11y`, and `test:unit` in parallel, then runs `vite build` and `size` once they pass.

5. **`ops/ci/check.sh` smarter orchestration**
   - Never run a redundant `cargo check` before `cargo clippy` (`clippy` is already a strict superset).
   - Scope Rust checks by changed path under `rust/crates/<crate>/`: when `playmat-engine` is untouched (e.g., changes only in `playmat-platform`, `playmat-protocol`, or `playmat-statediff`), run `cargo clippy` and `cargo nextest` only for the changed crate(s) and their reverse dependents. Keep `--all` and `--full` for full workspace sweeps.
   - Run independent areas (Java, Web, Rust) concurrently with buffered per-area output.
   - Add a `--remote` flag that forwards verification to `ops/ci/gcp-verify.sh` (Track 2).

6. **Local cleanup on `minivac`**
   - Prune `rust/target` (remove stale `target/debug/build` hash dirs and rebuild with `line-tables-only`, or run `cargo clean`) to reclaim ~200 GB on `/Volumes/Cosos`.
   - Keep `rust/target` on `/Volumes/Cosos` once verification moves to GCP Spot so internal boot NVMe keeps comfortable free space.

---

## 3. Track 2: Auto-Stopping GCP Spot Verification VM

### Verified GCP Environment (2026-12-23)

- Active `gcloud` account: `arcaniteamp@gmail.com`
- Active project: `multivac-club` (`919654942363`)
- Enabled APIs: `compute.googleapis.com`, `storage.googleapis.com` (`iap.googleapis.com` needs to be enabled for IAP-tunneled SSH)
- Existing VM instances: `0`
- `us-central1` quotas:

| Quota Metric | Limit | Usage |
| :--- | ---: | ---: |
| `CPUS` | 200 | 0 |
| `N2_CPUS` | 200 | 0 |
| `C2D_CPUS` | 100 | 0 |
| `C3_CPUS` | 24 | 0 |
| `T2D_CPUS` | 24 | 0 |
| `T2A_CPUS` | 96 | 0 |
| `SSD_TOTAL_GB` | 500 | 0 |
| `DISKS_TOTAL_GB` | 4096 | 0 |
| `PREEMPTIBLE_CPUS` | 0 | 0 |

> **Quota check to verify first:** `PREEMPTIBLE_CPUS` reports `limit=0` in `us-central1`. Confirm on the first Spot VM creation whether Spot VMs draw from the regular family quota (`C3_CPUS` / `C2D_CPUS`) or require submitting a `PREEMPTIBLE_CPUS` quota increase request in `us-central1` (or checking another region).

### VM Sizing & Cost Budget (Target: under \$40 to \$50/month out of ~\$100/month)

- **Primary option:** `c3-standard-22` (22 vCPU, 88 GB RAM, Sapphire Rapids). Strong single-core IPC helps `rustc` front-end compilation of `rules.rs`, and 22 vCPU fits inside `C3_CPUS=24`.
- **Alternative option:** `c2d-highcpu-32` (32 vCPU, 64 GB RAM). Higher thread count for parallel Web + Java + Rust + card shards, fits inside `C2D_CPUS=100`.
- **Provisioning model:** `--provisioning-model=SPOT --instance-termination-action=STOP` so preemption or idle shutdown preserves the persistent disk and warm caches.
- **Persistent disk:** 100 GB `pd-balanced` (~\$10/month) or `pd-ssd` (~\$17/month) holding warm `rust/target`, `~/.cargo`, `sccache`, `~/.m2`, and `Mage.Web.Client/node_modules`.
- **Estimated spend:**
  - Spot compute: roughly \$0.15 to \$0.35/hour (~\$0.01 per typical verification run).
  - 60 to 100 active hours/month = ~\$15 to \$35/month compute + \$10 to \$17/month disk = **~\$25 to \$52/month total**.
  - Configure GCP billing budget alerts at **\$50**, **\$80**, and **\$95**.

### Security & Networking

- **No public SSH port:** enable `iap.googleapis.com`, restrict firewall TCP 22 to Google IAP range `35.235.240.0/20`, and connect via `gcloud compute ssh --tunnel-through-iap` (optional alternative: join the private Tailscale network).
- **Least-privilege service account:** create a dedicated `playmat-verify` service account with only logging/monitoring write permissions (plus object read/write on a dedicated cache bucket if GCS caching is added later). No broad Editor scopes.

### Auto-Idle Shutdown (prevent wasted credits)

- Install a `systemd` timer (`playmat-idle-shutdown.timer`, firing every 5 minutes) calling `/usr/local/sbin/playmat-idle-shutdown.sh`.
- Shut down (`poweroff`) after **15 minutes** with:
  - zero active SSH/interactive sessions (`who`), and
  - no active verification lockfile (`/tmp/playmat-verify.lock` held via `flock`).

### Scripts to Implement

1. **`ops/ci/gcp-setup-vm.sh`** (idempotent)
   - Enables `iap.googleapis.com` if missing.
   - Creates the IAP SSH firewall rule and least-privilege service account.
   - Creates `playmat-verify` in `us-central1-a` (Ubuntu 24.04 LTS, Spot, `STOP` on termination, 100 GB `pd-balanced` or `pd-ssd`).
   - Installs build toolchain: Rust stable (`rustfmt`, `clippy`), `cargo-nextest`, `sccache`, `mold`, `clang`, OpenJDK 21, Maven, Node.js (matching `Mage.Web.Client/.nvmrc`), Playwright Chromium dependencies, `rsync`, `zstd`, and `actionlint`.
   - Configures `/etc/playmat-verify.env` (`RUSTC_WRAPPER=sccache`, `CARGO_TERM_COLOR=always`, `SCCACHE_DIR=/var/cache/sccache`, `SCCACHE_CACHE_SIZE=20G`).
   - Installs and enables `playmat-idle-shutdown.timer`.

2. **`ops/ci/gcp-verify.sh`**
   - Checks VM status; if `TERMINATED`, starts `playmat-verify` (~15 to 25s) and waits until IAP SSH accepts connections.
   - Syncs workspace delta with `rsync -az --delete` to `~/playmat/`, excluding heavy caches (`rust/target`, `Mage.Web.Client/node_modules`, `Mage.Web.Client/dist`, `**/target/`, `.eslintcache`, `playwright-report`, `test-results`).
   - Acquires `/tmp/playmat-verify.lock` via `flock`, runs `ops/ci/check.sh` (forwarding arguments such as `--all`, `--full`, `--java-tests`, `--e2e`, or an explicit command) with `RUSTC_WRAPPER=sccache` and `mold`.
   - Streams live output and returns the remote exit code.
   - Handles Spot preemption (`ssh` exit code `255`) clearly with a message explaining how to re-run once restarted.

3. **Integration in `ops/ci/check.sh`**
   - Add `--remote` flag to call `ops/ci/gcp-verify.sh` with the remaining arguments so developers and agents keep one unified entrypoint.

---

## 4. Track 3 (Optional): Self-Hosted Ephemeral GitHub Actions Runners on GCP Spot

After Track 2 is working smoothly, reuse the same GCP quota to eliminate GitHub-hosted runner bottlenecks and 16 GB RAM OOMs:

- Offload `rust.yml` (`lint`, `test`, `strict`) and `images.yml` (`amd64` Docker builds) to ephemeral GCP Spot runners (22 to 32 vCPU, 64 to 88 GB RAM).
- Expected payoff: 3 to 5x faster CI and container builds, and ability to restore higher optimization levels on `playmat-engine` if desired.
- **Strict security boundary:**
  - Only run trusted events (`push` to `master`, tags, and manual `workflow_dispatch`) on self-hosted GCP runners.
  - Keep external contributor `pull_request` workflows on GitHub-hosted `ubuntu-latest` so untrusted PR code never executes inside `multivac-club`.

---

## 5. Track 4 (Future Separate PR): Shard `playmat-engine` Card Handlers

Long-term architectural fix for both local and remote build speed:

- Currently `src/rules.rs` (38,023 lines) and `src/cards/` (6,267 files) are mutually coupled inside one crate (`cards` uses `use super::*;` into `rules.rs`, and `rules.rs` calls `cards::*` directly).
- Target layout:
  1. `playmat-engine-core`: `state`, `card`, `rules`, `view`, `replay`, `decide`, a runtime `CardRegistry` dispatch hook, and a `pub mod handler_prelude`.
  2. `playmat-cards-0` through `playmat-cards-7`: 8 alphabetical shard crates (~780 card files each) that compile in parallel across the GCP Spot VM's 22 to 32 cores (and `minivac`'s 8 P-cores).
  3. `playmat-engine`: thin facade crate registering all 8 shard crates into `playmat-engine-core`, keeping downstream crates (`playmat-ai`, `playmat-host`, `playmat-gateway`, workers) unchanged.
- Tradeoff: requires decoupling `rules -> cards` hooks and a mechanical codemod across the 6,267 card files. Keep this isolated in its own dedicated PR after Tracks 1 and 2 are benchmarked.

---

## 6. Implementation Order & Success Metrics

### Order of Execution

1. **Track 1 (build hygiene + local cleanup):** update `rust/Cargo.toml`, `rust/.cargo/config.toml`, `playmat-engine/build.rs`, `Mage.Web.Client/package.json`, `.gitignore`, `.github/workflows/web-client.yml`, and `ops/ci/check.sh`; prune `rust/target` on `minivac`.
2. **Track 2 step A (quota & billing check):** verify Spot VM creation in `us-central1-a` (resolving `PREEMPTIBLE_CPUS` if required) and create billing alerts (\$50 / \$80 / \$95).
3. **Track 2 step B (GCP scripts & bootstrap):** add `ops/ci/gcp-setup-vm.sh` and `ops/ci/gcp-verify.sh`, bootstrap `playmat-verify`, wire `ops/ci/check.sh --remote`, and benchmark cold vs warm runs.
4. **Track 3 (optional):** add self-hosted ephemeral Spot runner workflow integration for trusted `master`/tag/manual jobs.
5. **Track 4 (separate PR):** shard `playmat-engine` card handlers across 8 parallel crates.

### Target Metrics

- Local `/Volumes/Cosos` disk reclaimed: **~200 GB** (from 229 GB `rust/target` down to < 30 GB or unused locally)
- Leaf-crate Rust verify (e.g., `playmat-platform` only): **< 10s** warm on GCP Spot
- Incremental `playmat-engine` Rust verify: **< 20s** warm on GCP Spot (down from 3m 14s locally)
- Full Web Client verify (`typecheck`, `lint`, `test`, `test:a11y`, `vite build`, `size`): **< 35s** (down from 1m 34s)
- Full cross-stack verify (Java + Web + Rust): **< 60s** warm on GCP Spot
- Idle waste: **0 minutes beyond the 15-minute idle timer**
- Monthly GCP spend: **< \$50/month** (well within the ~\$100/month credit allowance)

---

## 7. Implementation Status & Measured Results (2026-12-23)

Tracks 1 and 2 are implemented and verified locally (not pushed yet):

- **Chosen Spot VM:** `playmat-verify` in `multivac-club` / `us-central1-a`, **`c3-highcpu-22`** (22 vCPU Intel Sapphire Rapids, 43 GiB RAM, 96 GB root FS on 100 GB `pd-balanced`), `SPOT` with `STOP` on termination, IAP-only SSH (`35.235.240.0/20`), least-privilege service account (`roles/logging.logWriter`, `roles/monitoring.metricWriter`), and `playmat-idle-shutdown.timer` active (15-minute idle poweroff). `PREEMPTIBLE_CPUS=0` did not block `c3-highcpu-22` Spot creation.
- **VM toolchain:** `rustc 1.100.1`, `cargo-nextest 0.9.154`, `sccache 0.22.0`, `mold 2.30.0`, `actionlint 1.7.12`, Node `v24.24.0`, OpenJDK `21.0.13.1`, Maven `3.8.7`.
- **Local disk reclaimed on `minivac`:** `cargo clean` removed **234,898 files (264.2 GiB)**; `/Volumes/Cosos` moved from 152 GB free (84% used) to **380 GB free (60% used)**.
- **VM disk footprint after full cold build:** **27 GB used / 70 GB free** (28% used), including warm `rust/target` (`line-tables-only`), `sccache` (182 MiB), `~/.m2`, and `node_modules`.
- **Sync fix applied:** excluded `.local/` (45 GB, gitignored) from the full `rsync` fallback and added a fast `tar` delta path when remote `HEAD` matches local `HEAD` (**10 to 11s** for 22 KB delta over IAP).

### Benchmark: Cold vs Warm on `playmat-verify` (`c3-highcpu-22` Spot)

| Step | Cold | Warm | Notes |
| :--- | ---: | ---: | :--- |
| Fast delta sync (22 KB) | 10s | 11s | `tar` over IAP when `HEAD` matches |
| `[rust] cargo fmt --check` | 2s | 4s | Workspace |
| `[rust] cargo clippy (workspace)` | 88s | **2s** (`1.10s`) | All 13 crates + all targets (`mold` + `sccache`) |
| `[rust] cargo nextest (workspace)` | 339s (222s build + 116.7s run) | **121s** (**0.28s build** + 119.7s run) | 389 passed, 2 skipped, 2 pre-existing shadow mismatches (`1739 match, 178 differ`) |
| `[web] npm ci` | 5s | 0s | Up to date |
| `[web] verify` (`test:a11y` / `lint` / `test:unit` / `typecheck` / `build:vite` / `size`) | 55s (0.4s / 46.3s / 16.0s / 32.3s / 8.5s / 0.2s) | 73s (0.2s / **2.5s** / 16.4s / 63.8s* / 8.2s / 0.2s) | *`typecheck` contended with the 22-core shadow corpus run |
| `[java] compile` (33-module reactor) | 186s | **7s** | Offline cached after cold download |
| `[java] targeted tests` (`SoloFoundationsTest,WebClientApiDocsTest`) | 37.3s | N/A | 20/20 passed (first test run on VM) |
| `[workflows] actionlint` | 0s | 0s | All workflows |
| **Combined parallel wall time** | **429s** | **128s** | Dominated by the ~120s Rust shadow corpus tests |

### Follow-ups (not yet executed)

- Configure GCP billing budget alerts at **\$50**, **\$80**, and **\$95** in the Cloud Console (requires billing account permissions).
- Investigate the 2 pre-existing shadow-corpus mismatches (`playmat-ai::mirror` and `playmat-engine::shadow`, `1739 match, 178 differ`) separately from this build optimization work.
- Optional future work: Track 3 (ephemeral self-hosted GitHub Actions Spot runners for trusted `master`/tag/manual jobs) and Track 4 (sharding `playmat-engine` card handlers across 8 parallel crates).

