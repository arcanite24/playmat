# Phase 8 training and comparison

Mana @ Home runs the Phase 8 trainer and the idle GPU worker on Multivac. The Colab fleet is deprecated. Leave its scheduled task disabled. Historical checkpoint and archive names still identify their original training platforms.

## Campaign behavior

- Launch `rust/rl/mana_phase8_campaign.py` with the existing state directory. The default sampler includes the four most recent rounds once, then samples older history without replacement. Allocation is proportional to rows in each round and suite, with older rows discounted by age. If recent data alone exceeds the budget, it is sampled proportionally. The 200,000 row budget includes the holdout. Deal pairs satisfying `(deal // 2) % 10 == 0` stay out of training.
- Each newly published self-play directory contains `replay_units.json` with seed spans, suite and learner hashes. Each training `report.json` records coverage under `replay`. Historical campaigns without metadata can recover the two Phase 8 suite names from their seed ranges. Unavailable learner identities are recorded as unknown.
- The daytime window splits each 20-game unit into two 10-game units **after** assigning the learner. Both halves keep the same models, and total games and cost are preserved. Gate and benchmark units also use 10 games during the day. Unit size is fixed at publication. Overnight publication uses 20 games. The configured full-power window is 01:00–09:00 local time.
- Windows monitors the worker and its inference subprocess separately. Three consecutive high CPU readings during play cause a release and 90-second cooldown. Keyboard and mouse activity, pause, battery and lost leases bypass that CPU grace period. Use the worker, model and inference scripts from the same build. The worker's signed updater uses the release tag, so an untagged local build will be replaced at startup.
- A soup follows parent weight hashes in `lineage.json` and stops at a promoted soup, missing record, incompatible model, quarantine or changed weight file. This intentionally allows a shorter first soup after a reset.
- Promotion requires a matching gate ID, candidate SHA, baseline SHA, promoted status and current coordinator champion. Meeting the finite-cap thresholds records a review recommendation only. The trainer never requests an admin override. A mismatched champion pauses new self-play. Before resuming, reconcile the approved coordinator network and local checkpoint and verify both bundle hashes.
- The campaign writes paired score intervals and gate details in the candidate's `evaluation.json`. A new champion also gets 120 games on `constructed-ood-1` against its predecessor. This is a separate diagnostic. Those results do not change the host@s6 rating.

## Reproduce the r65 experiment

From the repository root on Multivac, use a fresh output directory and the original r51–65 compacted data. The arms have separate outputs. They start from g61 soup and replay r62–65 with matched seeds, models, optimizer, low-priority settings and checkpoint averaging. The control intentionally reproduces the former chronological truncation.

```powershell
$state = "$HOME\mana-phase8\state"
$out = "$HOME\mana-phase8\replay-r65"
python rust/rl/phase8_compare.py --state $state --out $out --arm control
python rust/rl/phase8_compare.py --state $state --out $out --arm balanced
python rust/rl/phase8_screen.py --state $state --out $out holdout
python rust/rl/phase8_screen.py --state $state --out $out run
```

The holdout command compares the raw end-of-epoch and EMA report with the exported checkpoint and soup on the r65 holdout. The run command waits for gate 77, checks coverage and input hashes, then submits six regular match rounds. It checks progress every five minutes and resumes from `screen.json` and `accepted.json`. Only run one collector per output directory. Read `scores.json` for progress. After a restart, repeat the run command with the same output directory. No experimental result can promote a network.

Each of the three matchups (balanced vs control, balanced vs g61, control vs g61) gets 400 games on constructed-2 and 120 on constructed-ood-1. All arms play the same deal IDs per suite with seat swaps. Scores count a draw as half a point. The descriptive 95% interval uses the standard error of the mean across deal pairs. The delta against g61 is matched by pair ID. Worker-hour rates include completed, accepted units only. Compare them with wall time and releases from the worker log to measure wasted work.

The predeclared threshold for an independent 800-game confirmation is at least 51.5% against both opponents on constructed-2, a positive paired delta against g61 and at least 50% against both on the held-out suite. Confirmation uses fresh deals at the same priority as self-play. The coordinator prefers older rounds at equal priority, so existing self-play can finish and later rounds cannot indefinitely delay confirmation. Its lower 95% bound must exceed 50% to recommend review. Keep the existing champion otherwise. A new champion during the experiment does not change the frozen g61 reference.

## Subsequent experiments

Change one factor at a time after the control comparison. First use the existing `--policy-recent` window, then `--hardening-frac`, then `--lr`, `--muon-lr`, `--ema`, `--ckpt-ema` or `--soup-k`. A change in self-play mix requires newly generated games. Reusing archived rounds cannot measure it. Compare paired scores, held-out decks, accepted games per worker-hour and releases per completed unit. Defer extra search and model capacity until the measured gain warrants their cost.

For a one-variable archived replay, use the same comparison command with `--arm recent-3`, `recent-5`, `lr-half`, `muon-half`, `ema-995` or `no-parent-blend`. Each writes to its own directory. No variant enters the two-arm screen automatically.

For an opponent breakdown, run `python rust/rl/phase8_league_report.py --out league.json 257 258 261 262` from the repo root on Multivac. Those coordinator IDs correspond to r62–65. The report excludes mirrors and unmatched seats from opponent scores. Treat the rates as evidence for experiment design only. Self-play uses asymmetric search budgets, exploration and multiple matchups.

## Daytime capacity

The signed [v0.1.12 worker](https://github.com/arcanite24/mana-at-home/releases/tag/v0.1.12) was built from [61f0df59](https://github.com/arcanite24/playmat/commit/61f0df5936e6cdc4cb468e66fc2a6404afc03209). Future signed releases should include these worker changes. The inference scripts come from the signed repository archive. Check the installed executable with `playmat-worker.exe version` and check the archive tag in `repo/.mana-suites-tag`.

Multivac sets `MANA_FULL_POWER_HOURS=1-9`, `MANA_NIGHT_JOBS=12`, `MANA_DAY_JOBS=6` and `MANA_DAY_ADAPTIVE=1` in its worker launchers. Daytime GPU work starts at four jobs. A successful unit raises the target by one up to six. CPU and input interruptions reduce the target to two. At each lease the worker checks GPU 0. A reading of 76°C or hotter, less than 4 GiB free, utilization of 85% or higher, or missing telemetry caps that lease at two jobs. These are scheduling checks between assignments. The existing input, battery, sustained CPU and lease checks run during play. Daytime GPU batching waits 2 ms and yields for 4 ms at idle priority. The opt-in only affects scheduled workers.

Compare clean completions for the same gate, device and unit size. Sum games and divide by total runtime in hours. Track releases and wall time separately. To revert, remove the adaptive flag and restore two daytime jobs in both launchers. Reload the launcher at a unit boundary. Check that only one supervisor and one worker remain.

## Historical opponents

After filtering the accepted games, the trainer saves a per-suite summary in each round's `league.json`. It pools the previous six rounds for the exact champion hash. A challenger needs at least 32 seat-swapped pairs, an upper descriptive 95% bound below 50%, and a champion score below 45% after adding 20 virtual draws. Only recent, matching-architecture, non-quarantined raw bundles are eligible. The uploaded hash must match the recorded opponent.

The weakest qualifying matchup for each suite can replace the lowest-weight historical opponent in champion-led self-play. That slot is at most 10% of sampling weight. The learner, host anchor, mirror ratio, unit sizes, deal seeds and total number of models stay fixed. A missing report, missing checkpoint, champion change or lack of a qualifying slot falls back to the existing mixture. The result is a training signal, with no authority over promotion.

## Resuming the experiment queue

The Multivac task `ManaPhase8SweepR65` runs at sign-in and resumes the comparison and follow-up experiments. It is the sole owner of the r65 comparison runner. Do not run a second collector. To run it manually when the task is stopped, use the existing Python environment from the repo root.

```powershell
python rust/rl/phase8_sweep.py --state "$HOME\mana-phase8\state" --out "$HOME\mana-phase8\replay-r65"
```

After six scored matches and a terminal decision, the runner checks seeds, input metadata hashes and the g61 starting weights against the balanced run. It runs each of the six variants sequentially in a separate `sweep` directory. Before training each generation it waits for the live trainer to enter a waiting phase, with at least 8 GiB of free GPU memory, utilization below 80% and temperature below 76°C. The check is repeated before the final holdout. Each completed generation has a restart marker. Read `sweep/status.json` for progress and `sweep/holdout.json` for results. Preserve the archived r51–65 inputs until the experiments finish.

## Public training report

[Training](https://playmat.deimos.studio/swarm/training) combines coordinator status and gates with a same-origin `/mana-training.json` report. The Mac mini LaunchAgent `studio.deimos.mana.training` runs `ops/swarm/publish-phase8.py` every 120 seconds. The relay and `rust/rl/phase8_public.py` are installed together under `~/Library/Application Support/ManaTraining`. The relay sends the local collector over the existing private Multivac SSH alias, checks the aggregate output and timestamp, then replaces a single static file in the Hetzner web container. No new listening port or coordinator credentials are needed.

The page marks reports older than five minutes as stale. Check the agent's exit code and its local errors.log if the timestamp stops advancing. After a container replacement the relay restores the JSON on its next successful run. The web image must include the Training route to preserve the UI after deployment. The current release uses a static overlay built from production revision `1cc9a929baa7` with only the swarm UI changes. The prior index is in `/tmp/index.html.before-mana-012` inside that container.
