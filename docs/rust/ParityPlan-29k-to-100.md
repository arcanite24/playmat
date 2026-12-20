# Playmat Rust Card Parity Plan: 29,001 to 100%

Baseline commit: `ee62e0cb5e1` on branch `rust/card-parity-100` (local, unpushed).
Prepared from the post-`sm16` full census (`/tmp/report-sm16-r2.txt`, `/tmp/facts-pool.txt`, `rust/crates/playmat-engine/cards/cards.json`, `rust/crates/playmat-engine/cards/verified.txt`, `rust/upstream/ledger.toml`, and `scratch/skipped_cards.json`).

---

## 1. Executive Baseline

| Metric | Count | Share of Real Cards (`32,877`) | Notes |
| --- | ---: | ---: | --- |
| Total pool (`/tmp/facts-pool.txt`) | `33,768` | N/A | Includes `891` non-card entries (`795` `token:*`, `93` `emblem:*`, `3` `dungeon:*`) |
| Real cards in pool | `32,877` | `100.00%` | Excludes `token:*`, `emblem:*`, `dungeon:*` |
| Translated (`cards.json`) | `29,001` | `88.21%` | `0` transpiler crashes, `0` load errors |
| Verified (`cards/verified.txt`) | `27,592` | `83.92%` | All verified in 3+ matching Java shadow games |
| Translated but unverified | `1,409` | `4.29%` | `1,384` appeared in 96 historical factory dirs; `25` never tested |
| Untranslated real cards | `3,876` | `11.79%` | Breakdown below |
| Out-of-scope: Alchemy / digital-only | `41` | `0.12%` | `A-*`, `ConjureCardEffect`, `DraftFromSpellbookEffect`, `SeekCard`, `Perpetually`, `Specialize` |
| Out-of-scope: Un-set / playtest | `90` | `0.27%` | `UGL`, `UNH`, `UST`, `UND`, `UNF`, `HHO`, `PTG`, `CMB1`, `CMB2`, `MB2` |
| Missing Java edge cases | `2` | `0.01%` | `Heirloom Epic` (no facts), `Override` (MRD) |
| **Genuinely playable untranslated** | **`3,743`** | **`11.38%`** | True remaining target (`32,744` playable total) |

Note on the `29,001 / 32,973` vs `32,877` denominator: `96` metadata entries (`93` `emblem:*` and `3` `dungeon:*`) are in the pool alongside the `795` `token:*` entries, leaving `32,877` real cards (`32,744` playable once `41` Alchemy, `90` Un-set/playtest, and `2` missing-Java edge cases are separated out).

### Breakdown of the `3,743` Playable Untranslated Cards

| Complexity Bucket | Cards | Share | Characteristics |
| --- | ---: | ---: | --- |
| `0` inner classes | `1,581` | `42.2%` | Pure shared mechanics, framework classes, and transpiler gaps (no custom card inner class) |
| `1` inner class | `1,290` | `34.5%` | Single inner class (heavily overlapping `skipped_cards.json` and secondary shared blockers) |
| `2` inner classes | `673` | `18.0%` | Paired inner classes (e.g. effect + watcher, ability + effect, two related effects) |
| `3+` inner classes | `199` | `5.3%` | Complex multi-part cards |
| **Total** | **`3,743`** | **`100.0%`** | Includes **`288` cards that already have a `.rs` file** |

### Single-Inner Base Class Distribution (Playable, Including Skipped)

| Base Class | Count | Base Class | Count |
| --- | ---: | --- | ---: |
| `OneShotEffect` | `341` | `TargetPermanent` | `12` |
| `TriggeredAbilityImpl` | `159` | `RestrictionEffect` | `11` |
| `ReplacementEffectImpl` | `144` | `RedirectionEffect` | `11` |
| `ContinuousEffectImpl` | `83` | `StateTriggeredAbility` | `10` |
| `Watcher` | `79` | `CostModificationEffectImpl` | `9` |
| `ContinuousRuleModifyingEffectImpl` | `41` | `TargetCardInLibrary` | `9` |
| `CostImpl` | `32` | `PayCostToAttackBlockEffectImpl` | `8` |
| `DelayedTriggeredAbility` | `31` | `RestrictionUntapNotMoreThanEffect` | `8` |
| `PreventionEffectImpl` | `27` | `RollDieWithResultTableEffect` | `7` |
| `AsThoughEffectImpl` | `22` | `SearchTargetGraveyardHandLibraryForCardNameAndExileEffect` | `7` |
| `ManaEffect` | `20` | `ZoneChangeTriggeredAbility` | `5` |
| `RequirementEffect` | `18` | `VariableCostImpl` | `5` |
| `CopyApplier` | `15` | `BecomesBasicLandTargetEffect` / `ActivatedManaAbilityImpl` / `ActivatedAbilityImpl` | `4` each |
| `SearchEffect` | `13` | `CreateTokenEffect` | `3` |

### `skipped_cards.json` Clusters (`689` total, `686` still untranslated)

| Cluster | Count | Primary Missing Engine Hook |
| --- | ---: | --- |
| Trigger hooks | `176` | Generic `CardTrigger`, `StateTriggeredAbility`, `TriggerCause::Left(ObjId)`, base trigger mappings |
| Legacy unreasoned (`hw1..hw13`) | `174` | Needs re-triage once new hooks land |
| Replacement / static prompts | `62` | `Decider` prompt inside `replace_event` (`Handler::replacement_d`) |
| As-though hooks | `53` | Additional `AsThough` variants (cast from zone, pay mana, target, etc.) |
| Layer / continuous hooks | `52` | Additional `Layer` sublayers (e.g. `Layer.RulesEffects`, `Layer::Ability` queries) |
| Rule-modifying variants | `50` | Additional `Rule` variants (`REGENERATE`, cant-do variants) |
| Misc / one-offs | `44` | Per-card state, modal reflexive, opponent turn control, etc. |
| Damage / regen / life loss | `24` | `DamageCausesLifeLoss`, `REGENERATE` event |
| Requirement hooks | `20` | `Handler::requirement` (`RequirementEffect`) |
| Token creation event info | `18` | `EventType::CreateToken` carrying token definition / count |
| Un-set / subgame | `10` | Document as out-of-scope if un-set/subgame |
| Alternative cost hooks | `6` | `AlternativeCostSourceAbility` hook |

### Historical Verification & Upstream State
- **96 factory dirs**: `4,604` total games recorded (`3,800` match, `804` differ).
- **Upstream ledger (`rust/upstream/ledger.toml`)**: `292` pending, `139` ported, `341` not-needed.
- **`rust/crates/playmat-engine/cards/upstream-pending.txt`**: `2` lines.

---

## 2. Why We Need to Recalibrate

The previous strategy (small 30 to 40 card shared mechanics waves plus single-inner `OneShotEffect` handler waves) worked well up to `29,001`, but the low-hanging fruit is now depleted:

1. **Zero pure single-inner `OneShotEffect` cards remain.** Every remaining `OneShotEffect` card either already has a `.rs` file (`118+`), is blocked by a secondary shared mechanic, or sits behind a missing engine hook.
2. **Continuing at 35 cards/wave would require ~107 waves.** Most remaining time would be spent on Maven/H2 startup overhead, redundant `cargo clippy` rebuilds, and subagents re-skipping the same missing engine hooks.

Three multipliers cut the remaining effort dramatically:

1. **Framework handlers in `src/cards/`** (`rust/tools/card_handlers.py` already supports framework class names without an `Outer.` prefix across `effect`, `mana_ability`, `spend`, `condition`, `value`, `predicate`, `target`, and `trigger`). That lets parallel `run_workflow` subagents clear hundreds of the `1,581` `0-inner` cards with zero edits to shared files (`card.rs`, `rules.rs`, `state.rs`, `transpile.py`).
2. **Implement the 7 missing engine hooks before launching more handler waves.** Those hooks unblock ~650+ cards (most of `skipped_cards.json` plus the bulk of remaining `TriggeredAbilityImpl`, `ReplacementEffectImpl`, `PreventionEffectImpl`, `RequirementEffect`, `CostImpl`, and `Watcher` cards) and eliminate wasted subagent skips.
3. **Larger batched verification waves (`120` to `200` candidates) plus a replay-first sweep.** Replaying existing factory directories with zero Java re-recording immediately harvests already-fixed cards from `1,384` previously tested unverified cards, and larger batches amortize H2 recording and full CI rebuilds.

---

## 3. Phased Roadmap (Tracks 0 through 5)

```mermaid
flowchart LR
    T0["Track 0: Free Wins<br/>Replay sweep + 288 existing .rs"] --> T1["Track 1: 7 Engine Hooks<br/>+ Shared Mechanics sm17..sm20"]
    T1 --> T2["Track 2: Framework Handlers<br/>1,581 0-inner cards (FW-1..FW-4)"]
    T1 --> T3["Track 3: Inner-Class Waves<br/>skipped + 1/2/3+-inner (hw19..hw33)"]
    T2 --> T4["Track 4: Verification Sweep<br/>Pending & bug burn-down"]
    T3 --> T4
    T4 --> T5["Track 5: Finalization<br/>Ledger, Engine.md, Views, Full CI"]
```

### Track 0: Immediate Free Wins (~1 session, +400 to +700 verified, +60 to +100 translated)

#### 0A. Zero-Recording Replay Sweep & Never-Tested Batch
- Re-run `verify_factory.py replay` + `--min-games 3 verdicts` across existing factory dirs with significant historical mismatches (`hw14..hw18`, `sm15`, `sm16`, and older dirs). Recent shared fixes (e.g. `same_trigger`, `IN_GIVEN`, `to_you` prevention, `TargetPlayerGainControlSourceEffect`, `LoseAllAbilities` trigger suppression) likely flipped many older mismatches to passing without re-recording.
- Build one consolidated batch for the `25` never-tested translated cards plus remaining `pending` cards (`--procs 1 --threads 8`, `120` to `200` candidates).
- Fix the quick deferred `sm15` / `sm16` items:
  - `Sakashima the Impostor` (`sm16` `game-00131`, `game-00159`, `game-00173`): activated ability stack rule string prints `{2}{U}{U}: Return {this} to its owner's hand at the beginning of the next end step.` while Java prints `{2}{U}{U}: At the beginning of the next end step, return {this} to its owner's hand.`.
  - `Afterlife from the Loam` (`sm16` `game-00004`): `EachTargetPointer` failed to return target group `1` (`Sand Golem` in opponent graveyard).
  - `Olivia Voldaren` (`sm15` `game-00042`): diverged at answer `355` during activation priority after tapping lands.
  - `Unsubstantiate` (`sm15` `game-00297`): verify and document as upstream XMage commit `6db32fe4c01` (Dec 8, 2026) skew vs older `shadow/factory/game-spell-or-permanent-counts-itself.json`.
  - Remaining `sm16` deferred games: `game-00025`, `game-00053`, `game-00059`, `game-00108`, `game-00115`, `game-00177`, `game-00204`.

#### 0B. Clear Top Transpiler Blockers on the `288` Existing-`.rs` Cards
No new handler files needed, just unlock cards whose `.rs` files are already written:
1. `sagaAbility.addChapterEffect(...)` lambda with `ForEachPlayerTargetsAdjuster` (`7` cards, `3` with existing `.rs`).
2. `OverloadAbility.implementOverloadAbility(this, new ManaCostsImpl<>(...))` (`6` cards, `3` with existing `.rs`).
3. `granted TriggeredAbility without its rule text` (`6` cards, `3` with existing `.rs`: `Jace, Architect of Thought`, `Lighthouse Chronologist`, `Lord of Shatterskull Pass`, `Mistway Spy`, `Sensei Golden-Tail`, `Tamiyo Meets the Story Circle`).
4. `new VariableManaCost(VariableCostType.NORMAL)` (`6` cards, `3` with existing `.rs`).
5. `new TargetOpponent(0, Integer.MAX_VALUE, false)` (`4` cards, `2` with existing `.rs`).
6. `new TargetOpponentsChoicePermanent(...)` (`5` cards, `3` with existing `.rs`).
7. `a hand ability without a discard-this cost` (`2` with existing `.rs`).
8. `filter false` (`4` cards, `2` with existing `.rs`).
9. `sorcery timing on SimpleActivatedAbility` and `EachTargetPointer` gaps.

**Exit criteria**: Translated reaches `~29,080+`, verified rises toward `~28,100+`, `sm15`/`sm16` deferred quick wins cleared, all 4 CI gates green.

---

### Track 1: 7 High-Leverage Engine Hooks + Big Shared Mechanics (COMPLETE)

Committed on `rust/card-parity-100` (all 4 CI gates green at each milestone):

| Milestone | Commit | Translated | Verified | Summary |
| --- | --- | ---: | ---: | --- |
| Track 1A (engine hooks) | `c8116387baa` | `29,012` | `27,700` | `Trigger::State` + `TriggerCause::Left`, `Handler::replacement_d` + `Event::token`, `RequirementHook`, `Rule::CantRegenerate/CantDraw/CantGainLife`, `AsThough::NoDefender/SpendManaAsAnyColor`, `Handler::pay_cost` + `CostDef::CardCost`, `TurnWatch`/`Game::game_watch` |
| `sm17` | `fd57bd375d5` | `29,043` (`+31`) | `27,725` (`+25`) | `TapAttachedCost`, `ExileXFromYourGraveCost`, `ReturnToHandChosenControlledPermanentCost`, `SetBaseToughnessSourceEffect`, `DoUnlessControllerPaysEffect`, `FilterLandPermanent.nonbasicLand(s)`; fixed `Flash of Insight` (`item_rule` with costs) and `Winter, Cursed Rider` (`granted_wards` for `GainAbilityAllEffect`); `28/34` match |
| `sm18` | `b12eea6ebb5` | `29,107` (`+64`) | `27,772` (`+47`) | `BandingAbility` + `BandsWithOtherAbility` (combat formation, band blocking, damage assignment), `ExileFromHandCost` (`amount` + `set_x_from_cmc` + `ExileFromHandCostCardConvertedMana`), `TapForManaAllTriggeredManaAbility` (local vars + `condition`), `EnchantedTappedTriggeredManaAbility` (`Dawn's Reflection`, `Utopia Sprawl`, `Overgrowth`), `BoostAllOfChosenSubtypeEffect`, `OverloadAbility` (`TargetPlayer`), `BushidoAbility` rule text; `37/54` match |
| `sm19` | `421d435c387` | `29,129` (`+22`) | `27,784` (`+12`) | `BecomesCreatureAttachedWithActivatedAbilityOrSpellEffect` (6 `Genju`s), `TapVariableTargetCost`, `BoostTargetWhileSourceTappedEffect` (`Duration.Custom` + `SourceTappedCondition.TAPPED`, pruned in `fire_untapped`), `creature token` `BushidoAbility`/`BoostSourceEffect` rule texts; `14/24` match |

Deferred from Track 1B to Track 3/4: `MiracleAbility` (`draw()` has 21+ call sites without `Decider`), `LicidAbility` (requires dynamic `SpecialAction` removal), and `OfferingAbility` (instant-timing sacrifice cost reduction).

#### 1A. The 7 Engine Hooks (`card.rs`, `state.rs`, `rules.rs`, `card_statics.rs`, `cards/mod.rs`, `transpile.py`, `card_handlers.py`)

| # | Hook | Design | Primary Unlocks |
| --- | --- | --- | --- |
| 1 | Generic `CardTrigger` + `StateTriggeredAbility` + `TriggerCause::Left(ObjId)` | Allow `Handler::trigger` to subscribe to `&[EventType]` with event context (`left_obj`, `damage_amount`, `player`, etc.) plus state-triggered checks in `state_based_actions` / `processAction`. | `176` skipped, `159` `TriggeredAbilityImpl`, `31` `DelayedTriggeredAbility`, `10` `StateTriggeredAbility` |
| 2 | `Handler::replacement_d` (Decider-capable replacement) + `CreateToken` info + `DamageCausesLifeLoss` / `Regenerate` events | Thread `Option<&mut dyn Decider>` into `card_statics::replace_event` (19 call sites in `rules.rs`; pure state-query sites pass `None` and skip Decider-requiring replacements). Carry token def/count on `EventType::CreateToken`. Add `DamageCausesLifeLoss` and `Regenerate` events. Also enables `MiracleAbility` if threaded into `draw_one`. | `62` Decider skipped, `18` CreateToken skipped, `24` damage/regen skipped, `144` `ReplacementEffectImpl`, `27` `PreventionEffectImpl`, `16` `MiracleAbility` |
| 3 | `Handler::requirement` | Add `Requirement` hook queried in `declare_attackers` / `declare_blockers` legal combat checks (must attack/block, must attack if able, pay-cost-to-attack-or-block, untap-not-more-than). | `20` skipped, `18` `RequirementEffect`, `8` `PayCostToAttackBlockEffectImpl`, `8` `RestrictionUntapNotMoreThanEffect` |
| 4 | Extended `AsThough`, `Rule`, `Layer`, and `AlternativeCost` static hooks | Add missing `AsThough` variants (cast-from-zone, mana-as-though, target-as-though), `Rule` variants (cant-regenerate, cant-be-blocked, cant-sacrifice), `Layer::RulesEffects` / `Layer::Ability` query support, and `AlternativeCostSourceAbility` hook. | `53` `AsThough` skipped, `52` `Layer` skipped, `50` `Rule` skipped, `6` `AlternativeCost` skipped |
| 5 | `Handler::cost`, `Handler::copy_applier`, and per-card `Watcher` storage | Add `Handler::cost` (`can_pay` + `pay` with `Decider`) and `Handler::copy_applier` hook. Add lightweight `card_watchers: Vec<(String, ObjId, i32)>` / generic per-card state map on `Game` (cleared/updated at turn/step boundaries) or translate common watchers directly into existing `TurnWatch` counters. | `32` `CostImpl`, `5` `VariableCostImpl`, `15` `CopyApplier`, `79` `Watcher` |
| 6 | Target adjusters, modes, and missing target/filter constructors | Generalize `setTargetAdjuster` (`47` cards), `getModes` (`15` cards), `TargetPlayer(min, max, notTarget, filter)` (`15` cards), `TargetPermanentOrPlayer` (`6` cards), `TargetSacrificeCreatureEachPlayer`, `2,filter`, and `FilterLandPermanent.nonbasic`. | `~100+` `0-inner` and multi-inner cards |
| 7 | Rule-string & copy-applier extraction cleanup | Cleanly extract rule text for `copy applier ability without its rule text` (`5`+), `creature token ability without a text` (`5`+), `granted ... without its rule text`, and `delayed trigger` edge cases in `transpile.py`. | `~20+` immediate unlocks |

#### 1B. High-Yield Shared Mechanics Waves (`sm17`..`sm20`)

| Wave | Targets | Cards | Notes |
| --- | --- | ---: | --- |
| `sm17` | `BandingAbility` + `BandsWithOtherAbility` | `44` | Implement XMage `Combat.java:425-540` band formation + `CombatGroup.java:114-145` damage assignment |
| `sm18` | `SimpleManaAbility` gaps + `ManaEffect` framework + `AnyColorManaAbility` (4-arg/zone) + `EnchantedTappedTriggeredManaAbility` + `TapForManaAllTriggeredManaAbility` | `60+` | Check `card_handlers.mana_ability` coverage first to avoid duplicate code |
| `sm19` | `MiracleAbility` (`16`), `LicidAbility` (`12`), `flipToken` (`11`), `ChancellorAbility` (`7`), `OfferingAbility` (`6`) | `52` | `MiracleAbility` depends on Hook 2 (`Decider` in `draw_one`) |
| `sm20` | `Duration.Custom` (`15`), `ExileXFromYourGraveCost` (`10`), `GainAbilityControlledSpellsEffect` (`7`), `DoUnlessControllerPaysEffect` (`7`), `BecomesCreatureAttachedWithActivatedAbilityOrSpellEffect` (`6`), `ReturnToHandChosenControlledPermanentCost` (`5`), `SetBaseToughnessSourceEffect` (`5`), `TapAttachedCost` (`5`), `ExileFromHandCost` (`5`), `ConditionalRequirementEffect` (`5`), `RulebreakerAbility` (`5`) | `75+` | Batch in 2 focused commits if any single mechanic is tricky |

**Exit criteria**: Translated reaches `~29,400` to `29,600`, all 7 engine hooks committed and green on all 4 CI gates, `skipped_cards.json` largely unblocked.

---

### Track 2: Parallel Framework-Handler & Transpiler Waves (`1,581` `0-inner` Cards, ~2 to 3 sessions)

Because `card_handlers.py` supports framework class names with no `Outer.` prefix, parallel `run_workflow` subagents can write isolated `src/cards/<framework_name>.rs` files with zero merge conflicts.

| Wave | Scope | Approx. Cards | Strategy |
| --- | --- | ---: | --- |
| `FW-1` | `condition` (`187`) + `amount` / `DynamicValue` (`52`) | `~239` | Parallel `run_workflow` subagents writing `Handler::condition` and `Handler::value` |
| `FW-2` | `predicate` (`133`) + `target` (`23`) + `cost` (`70`) | `~226` | Parallel `run_workflow` subagents writing `Handler::predicate`, `Handler::target`, and `Handler::cost` |
| `FW-3a` | Framework `effect` classes (first half) | `~160` | Parallel `run_workflow` subagents writing `Handler::effect` (pure `OneShotEffect` / simple continuous) |
| `FW-3b` | Framework `effect` classes (second half) | `~157` | Parallel `run_workflow` subagents including `PreventDamageToTargetMultiAmountEffect`, `AddCountersPlayersEffect`, `UnlessPaysDelayedEffect`, `FaceVillainousChoiceOpponentsEffect`, `AssimilateTargetEffect` |
| `FW-4` | Framework `ability` (`278` remaining) + `expression` (`207`) + `statement` (`104`) + `argument` (`51`) + `filter` (`43`) | `~350+` | Mixed: shared transpiler rules for repeated patterns + framework handlers where supported |

**Exit criteria**: Almost all `0-inner` cards translated (`~30,700+` total translated), remaining `0-inner` entries documented as genuine edge cases or non-deck cards.

#### Completed Track 2 Waves

| Wave | Commit | Translated | Verified | Highlights |
| --- | --- | ---: | ---: | --- |
| `FW-1` | `4f305ef037c` | `29,203` (`+74`) | `27,841` (`+57`) | 46/55 framework `condition`/`value`/`predicate`/`cost` handlers (`src/cards/fw_*.rs`); fixed 3 handlers during replay (`46/66` match); `shadow/parity-fw-1/` |
| `FW-3a` | `971a95c6e6c` | `29,281` (`+78`) | `27,897` (`+56`) | 49/56 `OneShotEffect` handlers (`src/cards/fw_*.rs`); fixed `fw_balance_effect.rs` and `fw_destroy_target_at_beginning_of_next_end_step_effect.rs` (`42/70` match); `shadow/parity-fw-3a/` |
| `FW-3b` | `a54be349b59` | `29,345` (`+64`) | `27,949` (`+52`) | 46/72 continuous/replacement/static `Effect` handlers (dropped 2 mana-effect handlers that shadowed native mana abilities); `52/60` match; `shadow/parity-fw-3b/` |
| `FW-4` | `df2a1a639c4` | `29,396` (`+51`) | `27,999` (`+50`) | Fixed `Vrondiss` CRASH (`flag()`), `DamageAttachedControllerEffect` LKI fallback (`Binding Agony`), 4 rule-string tweaks (`fw-3a` `46/70` `+1`, `fw-3b` `57/60` `+2`), plus `transpile.py`/engine rules (`MonarchIsNotSet`, `CardsInAnyLibrary`, `MostCommonColor`, `TotalPermanentsManaValue`, `Chroma`, `AttachedToPredicate`, `CantBeCopiedSourceEffect`, `DrawCardTargetEffect::optional`, `Trigger::DiesOwner`, `CopyApplierDef::add_card_types`, `DefendingPlayerControlsSourceAttackingCondition`, `ManaCostsImpl` extra parens, `TargetAnyTarget(n/min,max)`, `withConditionTextAtEnd`, `ProtectionAbility.from`); `45/46` match (`+47` verified); `shadow/parity-fw-4/` |

Remaining `0-inner` playable census after `FW-4` (`report-fw4.txt`): `0` crashes, `3,473` total playable failures (`1,179` with `0` inner classes, down from `1,581` at baseline; `8` `no card facts`). By kind: `ability` (`237`), `effect` (`170`), `expression` (`167`), `condition` (`141`), `predicate` (`111`), `statement` (`106`), `argument` (`40`), `filter` (`35`), `cost` (`27`), `creature` (`21`), `amount` (`17`), `target` (`17`). Top remaining items are deferred/out-of-scope mechanics and non-trivial shared hooks: `this.getSpellAbility` / `setTargetAdjuster` / `setCostAdjuster` (`46`), Alchemy `ConjureCardEffect` / `DraftFromSpellbookEffect` (`25`), `MiracleAbility` (`14`, deferred), `LicidAbility` (`12`, deferred), `OfferingAbility` (deferred), `Planechase` (`WillOfThePlaneswalkersEffect`), `ability.getModes` (`8`), `GainAbilityControlledSpellsEffect` (`7`), `SimpleManaAbility` (`7`), `AbilityPredicate` (`6`), and unordered multi-token `CreateTokenEffect` (`6`).

---

### Track 3: Parallel Inner-Class Handler Waves via `run_workflow` (~4 to 5 sessions)

Now that Tracks 1 and 2 have eliminated missing hooks and secondary shared blockers, every subagent wave should achieve a very high hit rate (minimal skips).

| Waves | Target Pool | Wave Size | Est. Cards | Notes |
| --- | --- | ---: | ---: | --- |
| `hw19`..`hw22` | Re-triage and implement unblocked `skipped_cards.json` (incl. `174` legacy unreasoned) | `150` to `180` | `~650` | Re-run census first; drop confirmed un-set/subgame/Alchemy cards into `docs/rust/Engine.md` |
| `hw23`..`hw26` | Remaining `1-inner` playable cards (not previously skipped) | `150` | `~600` | Group by base class (`OneShotEffect`, `TriggeredAbilityImpl`, `ReplacementEffectImpl`, `ContinuousEffectImpl`, `Watcher`, `CostImpl`, `ManaEffect`, `RequirementEffect`, `SearchEffect`, `CopyApplier`) |
| `hw27`..`hw31` | `2-inner` playable cards | `135` to `145` | `~673` | Put both inner classes in one `.rs` file per card so related state/logic stays local |
| `hw32`..`hw33` | `3+`-inner playable cards | `100` | `~199` | Dedicated complex wave; inspect any card with `4+` inner classes carefully before spawning |

**Subagent prompt hygiene (learned from `hw14..hw18`)**:
- Always include exact Java `rule` / `staticText` strings on granted abilities and delayed triggers (`hw14`, `sm16`).
- Check enum names (`Color::U`, `Color::B`, not `Color::Blue`/`Color::Black`; `AbilityDef::SimpleActivatedAbility`, not `CrewAbility`).
- Use `game.obj(id).def.colors` merged with `def.cost.colors()` instead of `.colors()` on `Arc<CardDef>`.
- Never call `state_based_actions(game)` where Java calls `game.processAction()` (`stalking_yeti.rs`).
- Use `untap(game.obj_mut(id))` (1 arg), `game.battlefield.iter()` (not `&game.battlefield`), and `ObjId(u32)`.
- Re-check `IN_GIVEN` / cross-layer recursion when adding new `Layer::Ability` handlers.

**Exit criteria**: All `3,743` genuinely playable cards translated (`~32,744` / `32,877` real cards; remaining `133` documented out-of-scope or missing-Java).

---

### Track 4: Consolidated Verification Sweep & Mismatch Burn-Down

- Run large consolidated batches (`120` to `200` candidates/batch, `--procs 1 --threads 8`) for every remaining `pending`, `bug`, or untested translated card.
- Maintain a single structured mismatch triage loop:
  1. Group failures by first differing trace line or rule-string mismatch (most clusters are 1-line rule strings or shared helpers).
  2. Fix Rust bugs, re-run the mandatory load gate, replay without re-recording.
  3. For suspected Java bugs, inspect the exact XMage `.java` lines. If proven upstream Java bug or `HashMap` non-determinism, add a concise doc comment in the handler/engine matching Java (or mark as documented exception) and log it in `docs/rust/Engine.md`.
- Promote exclusively via `verify_factory.py --work ... --min-games 3 --write verdicts`. Never hand-edit `cards/verified.txt`.
- Add 4 diverse matched fixtures per major wave under `rust/crates/playmat-engine/shadow/`.

**Exit criteria**: `0` playable untranslated cards, `0` unverified playable cards (excluding documented Java bugs / non-determinism / Alchemy / Un-set).

---

### Track 5: Finalization & Full CI Sign-Off

1. **Upstream sync**:
   - Port remaining `292` `pending` items in `rust/upstream/ledger.toml` (marking `status = "ported"` or `status = "not-needed"` as appropriate).
   - Confirm `rust/crates/playmat-engine/cards/upstream-pending.txt` is empty.
2. **Documentation & metadata**:
   - Update `docs/rust/Engine.md` with all proven upstream XMage Java bugs (`#1` through `#49+`, including `#46 Fraying Line`, `#47 Cyclone`, `#48 Lure of Prey`, `#49 Xathrid Gorgon`, Dec 8 `TargetSpellOrPermanent` skew, and `HashMap` unordered multi-token creation), plus the exact list of `41` Alchemy, `90` Un-set/playtest, and `2` missing-Java exclusions.
   - Regenerate `views.json.gz`.
   - Update `rust/tools/progress-plan.json` and `site/rust/progress.json`.
3. **Full Workspace CI**:
   - `cargo fmt --manifest-path rust/Cargo.toml --all -- --check`
   - `cargo clippy --manifest-path rust/Cargo.toml --workspace --all-targets --locked -- -D warnings`
   - `cargo test --manifest-path rust/Cargo.toml -p playmat-engine --lib every_verified_card_loads -- --nocapture > /tmp/load-final.txt 2>&1` (exit `0` and no unloaded cards)
   - `cargo test --manifest-path rust/Cargo.toml -p playmat-engine --test shadow` (`0 differ`)
   - `cargo test --manifest-path rust/Cargo.toml --workspace`
   - `cargo check --manifest-path rust/Cargo.toml -p playmat-ai --features strict`
4. **Cleanup**: Remove temporary scratch files under `/tmp` (`report-*.txt`, `load-*.txt`, `*_gained.txt`, `cards-before-*.txt`).

---

## 4. Operational Optimization Playbook & Guardrails

| Rule | Exact Command / Practice | Why |
| --- | --- | --- |
| Always use the full 33,768 pool | `python3 rust/tools/transpile.py --pool /tmp/facts-pool.txt --report /tmp/report-<wave>.txt` | Never use `full-pool.txt` |
| Always use `--procs 1 --threads 8` | `python3 rust/tools/verify_factory.py --work "$PWD/.local/rust-port/parity-factory/<wave>" --procs 1 --threads 8 record` | `--procs 4` triggers an H2 `AUTO_SERVER` TCP hang |
| Mandatory load gate before every record/replay | `cargo test --manifest-path rust/Cargo.toml -p playmat-engine --lib every_verified_card_loads -- --nocapture > /tmp/load-<wave>.txt 2>&1 && ! grep -q "cards of the pool the engine can't load yet" /tmp/load-<wave>.txt` | Must be `--lib` (not `--test shadow`); never mask exit codes with `tee` |
| Batch sizing | `120` to `200` candidates per factory wave | Amortizes Maven/H2 startup and full CI rebuilds while staying easy to triage |
| Replay before re-recording | Always run `replay` on existing factory dirs after shared fixes | Zero Java cost; recovers fixed mismatches immediately |
| No concurrent heavy jobs | Never run two `transpile.py`/Maven H2 jobs at once or edit `rust/` during `record`/`replay` | Prevents H2 locks and inconsistent replays |
| Verification integrity | Promote only via `verify_factory.py --min-games 3 --write verdicts` | Never hand-add unverified cards to `cards/verified.txt` |
| Leave unrelated server alone | Do not kill PID `8901` | Unrelated `Mage.Server` dev server |
| Git & writing hygiene | Local commits only (do not push unless asked), no AI attribution trailers, no em-dashes, no emojis | Repository and user rules |
| Python 3.11 gotcha | Avoid backslashes inside f-string expressions | Host runs Python `3.11.13` |
| File format gotcha | `cards.json` is a JSON list of objects with `"name"` (not a dict) | Avoids repeated script errors |

### Fast Blocker Inspection Snippet
Use this at the start of every wave to pick the exact highest-ROI batch:
```bash
python3 -c '
import json, os, re
from collections import Counter
pool = {l.strip() for l in open("/tmp/facts-pool.txt") if l.strip() and not l.startswith(("token:", "emblem:", "dungeon:"))}
translated = {c["name"] for c in json.load(open("rust/crates/playmat-engine/cards/cards.json"))}
rs = set(os.listdir("rust/crates/playmat-engine/src/cards"))
slug = lambda s: re.sub(r"[^a-z0-9]+", "_", s.lower()).strip("_") + ".rs"
rep = {}
for l in open("/tmp/report-sm16-r2.txt"):
    i = l.find(": ")
    while i != -1:
        if l[:i] in pool:
            rep[l[:i]] = l[i+2:].strip(); break
        i = l.find(": ", i+2)
c_all = Counter(r for n, r in rep.items() if n not in translated)
c_rs = Counter(r for n, r in rep.items() if n not in translated and slug(n) in rs)
print("Existing .rs untranslated:", sum(c_rs.values()))
for r, k in c_rs.most_common(15): print(f"  {k:3d}  {r[:90]}")
print("Top overall:")
for r, k in c_all.most_common(25): print(f"  {k:3d}  {r[:90]}")
'
```

---

## 5. Milestone Checklist

- [x] `29,001` translated / `27,592` verified (commit `ee62e0cb5e1`)
- [x] **Track 0 complete**: Replay sweep (`+58` verified), `shared-wave-16` re-replay (`+3` verified, `Sakashima the Impostor` & `Afterlife from the Loam` fixed), Track 0B transpiler unlocks (`+11` translated -> `29,012`), consolidated `track0-wave` (`+47` verified -> `27,700` total, `+108` verified in Track 0)
- [x] **Track 1 complete**: Track 1A (`c8116387baa`, 7 engine hooks) + `sm17..sm19` (`fd57bd375d5`, `b12eea6ebb5`, `421d435c387`; `29,129` translated / `27,784` verified; `MiracleAbility`, `LicidAbility`, and `OfferingAbility` deferred to Track 3/4)
- [x] **Track 2 complete**: Framework and transpiler waves `FW-1` (`4f305ef037c`), `FW-3a` (`971a95c6e6c`), `FW-3b` (`a54be349b59`), and `FW-4` (`df2a1a639c4`) merged (`29,396` translated / `27,999` verified; `1,179` remaining `0-inner` playable entries cataloged, `0` crashes)
- [ ] **Track 3 complete**: `hw19..hw33` merged (`~32,744` playable cards translated, `100%` playable translation coverage)
- [ ] **Track 4 complete**: Verification backlog burned down to `0` playable `pending`/`bug` cards
- [ ] **Track 5 complete**: `ledger.toml` synced, `upstream-pending.txt` empty, `docs/rust/Engine.md` & `views.json.gz` & progress JSON updated, full workspace CI + `playmat-ai/strict` green
