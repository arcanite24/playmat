//! What a learned policy sees (#390 Track B, Obs v2): one seat's observation of a game as numbers, sparse
//! relational edges between entities, and each candidate answer linked to its entity token.
//!
//! An observation has three parts:
//!
//! - global features (`GLOB_F = 81`): `0..65` match v1 (`fitted::features`, life, zones, lands, step, query kind) so
//!   v1/Wave A `.pmnet` models can slice `&glob[..65]` cleanly; `65..81` add per-color untapped mana sources for both
//!   players `(W,U,B,R,G,C)`, incoming/outgoing unblocked combat damage vs life, and top-of-stack targeting/spell flags.
//! - entities (`ENT_F = 49` each, plus card bucket and sparse relational edge `(ent_rel_idx, ent_rel_type)`), in order:
//!   distinct stack items (top-first, never deduplicated against permanents), own battlefield, opponent battlefield,
//!   own hand, playable/face-up exile, and top-K graveyards (own then opponent), capped at `MAX_ENT = 80`.
//! - actions (`ACT_F = 65` each, plus card bucket and `act_ent_idx` pointing to the entity token the action names).
//!
//! `observe` never reads what the seat can't know: opponent's hidden hand cards, any library's order or contents, or
//! face-down exile the seat cannot play. `tests/self_play.rs` verifies zero leakage across resampled hidden states.

use crate::fitted;
use crate::fm::Fm;
use playmat_engine::card::{AbilityDef, CardDef, CardType, Color, CostDef, EffectDef, ManaCost};
use playmat_engine::decide::{Answer, Query};
use playmat_engine::rules;
use playmat_engine::state::{Game, ObjId, Seat, StackItem, Step, Target, Zone};

/// Legacy v4 features per entity (prefix of `ENT_F` for backward-compatible `.pmnet` & `Obs-v4` models)
pub const ENT_F_V4: usize = 49;
/// Legacy v5 features per entity (`65`, prefix of `ENT_F` for backward-compatible `Obs-v5` servers)
pub const ENT_F_V5: usize = ENT_F_V4 + 16;
/// Features per entity (`Obs-v6`: `0..65` v5 prefix + `65..81` mana production, crew/saga/alt-cast/engine/trample = `81`)
pub const ENT_F: usize = ENT_F_V5 + 16;
/// Legacy v1 global feature width (prefix of `GLOB_F` for backward-compatible `.pmnet` loading)
pub const GLOB_F_V1: usize = 17 + 22 + 13 + 13;
/// Legacy v2 global feature width (prefix of `GLOB_F` for backward-compatible `.pmnet` loading)
pub const GLOB_F_V2: usize = GLOB_F_V1 + 16;
/// Legacy v3 global feature width (prefix of `GLOB_F` for backward-compatible `.pmnet` loading)
pub const GLOB_F_V3: usize = GLOB_F_V2 + 8;
/// Legacy v4 global feature width (`97`, prefix of `GLOB_F` for backward-compatible `Obs-v4` models)
pub const GLOB_F_V4: usize = GLOB_F_V3 + 8;
/// Legacy v5 global feature width (`113`, prefix of `GLOB_F` for backward-compatible `Obs-v5` servers)
pub const GLOB_F_V5: usize = GLOB_F_V4 + 16;
/// Global features (`Obs-v6`: `113` v5 prefix + `16` land-drops/dork-ramp/delirium/GY-reanimate/crew/clock = `129`)
pub const GLOB_F: usize = GLOB_F_V5 + 16;
/// Legacy v5 width of structured public-belief summary vector (`8`)
pub const BELIEF_META_F_V5: usize = 8;
/// Width of `Obs-v6` structured public-belief summary vector (`belief_meta.f16` = `12`)
pub const BELIEF_META_F: usize = 12;
/// Legacy v4 features per action (`16 + ENT_F_V4 = 65`, prefix of `ACT_F`)
pub const ACT_F_V4: usize = 16 + ENT_F_V4;
/// Legacy v5 features per action (`77`, prefix of `ACT_F` for backward-compatible `Obs-v5` servers)
pub const ACT_F_V5: usize = ACT_F_V4 + 12;
/// Features per action (`Obs-v6`: `77` v5 prefix + `16` tutor-mana/omen-face/crew/combat-trade/or-cost/X = `93`)
pub const ACT_F: usize = ACT_F_V5 + 16;
/// Legacy v4 entity cap (`80`, used when projecting onto `Obs-v4` servers)
pub const MAX_ENT_V4: usize = 80;
/// Most entities in one observation (`Obs-v6` Go-Wide & smart GY grouping)
pub const MAX_ENT: usize = 96;
/// Number of relational edge slots stored per entity in `Obs-v5`/`Obs-v6` (`ent_rel_idx` / `ent_rel_type` length = `n_ents * REL_K`)
pub const REL_K: usize = 3;
/// Hash buckets for card names (0: no card)
pub const BUCKETS: u32 = 4096;
/// Expanded Phase 7 canonical card registry table size (`1..=16483` collision-free verified cards, `24577..=32767` FNV-1a fallback)
pub const BUCKETS_32K: usize = 32_768;
/// Start of unverified/token/synthetic FNV-1a fallback band inside `BUCKETS_32K` (`24577..=32767`)
pub const REGISTRY_32K_FALLBACK_START: u32 = 24_577;
/// Sentinel index when an entity has no relational target or an action names no visible entity
pub const NO_ENT: u8 = 255;
/// Number of directed relational edge types (1: stack->target, 2: blocker->attacker, 3: aura/equip->attached, 4: stack->source)
pub const NUM_REL_TYPES: usize = 4;

/// Top-K distinct prioritized graveyard groups per player included as entities (`Obs-v6`: top-16 per player)
const GY_TOP_K: usize = 16;

/// One seat's view of a game at a question
#[derive(Clone, Debug, Default)]
pub struct Obs {
    pub glob: Vec<f32>,
    /// `ENT_F` features per entity, flat
    pub ents: Vec<f32>,
    pub ent_ids: Vec<u32>,
    /// Primary relational edge per entity: target entity index (`0..n_ents`, or `NO_ENT`)
    pub ent_rel_idx: Vec<u8>,
    /// Primary relational edge type per entity (`0` none, `1` stack->target, `2` blocker->attacker,
    /// `3` aura/equip->attached, `4` stack->source)
    pub ent_rel_type: Vec<u8>,
    /// `ACT_F` features per action, flat
    pub acts: Vec<f32>,
    pub act_ids: Vec<u32>,
    /// Entity index in `0..n_ents` named by each candidate action (or `NO_ENT`)
    pub act_ent_idx: Vec<u8>,
}

impl Obs {
    pub fn n_ents(&self) -> usize {
        self.ent_ids.len()
    }
    pub fn n_acts(&self) -> usize {
        self.act_ids.len()
    }

    /// 128-bit content hash of all observable features for exact neural-evaluation memoization.
    pub fn hash128(&self) -> (u64, u64) {
        let mut h1 = 0xcbf2_9ce4_8422_2325u64;
        let mut h2 = 0x9e37_79b9_7f4a_7c15u64;
        let mut mix = |v: u64| {
            h1 ^= v;
            h1 = h1.wrapping_mul(0x0100_0000_01b3);
            h2 = h2.wrapping_add(v ^ (v >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        };
        mix(self.glob.len() as u64);
        mix(self.ent_ids.len() as u64);
        mix(self.act_ids.len() as u64);
        for &x in &self.glob {
            mix(if x == 0.0 { 0 } else { x.to_bits() as u64 });
        }
        for &x in &self.ents {
            mix(if x == 0.0 { 0 } else { x.to_bits() as u64 });
        }
        for &id in &self.ent_ids {
            mix(id as u64);
        }
        for (&ri, &rt) in self.ent_rel_idx.iter().zip(&self.ent_rel_type) {
            mix(((ri as u64) << 8) | (rt as u64));
        }
        for &x in &self.acts {
            mix(if x == 0.0 { 0 } else { x.to_bits() as u64 });
        }
        for &id in &self.act_ids {
            mix(id as u64);
        }
        for &ae in &self.act_ent_idx {
            mix(ae as u64);
        }
        (h1, h2)
    }
}

const CARD_REGISTRY_32K_RAW: &str = include_str!("card_registry_32k.txt");

static REGISTRY_32K: std::sync::OnceLock<std::collections::HashMap<&'static str, u32>> = std::sync::OnceLock::new();

fn registry_32k() -> &'static std::collections::HashMap<&'static str, u32> {
    REGISTRY_32K.get_or_init(|| {
        let mut map = std::collections::HashMap::with_capacity(16_483);
        for (idx, line) in CARD_REGISTRY_32K_RAW.lines().enumerate() {
            let name = line.trim_end_matches('\r');
            if !name.is_empty() {
                map.insert(name, (idx + 1) as u32);
            }
        }
        map
    })
}

#[inline]
fn fnv1a_64(name: &str) -> u64 {
    name.bytes().fold(0xcbf2_9ce4_8422_2325u64, |h, b| (h ^ b as u64).wrapping_mul(0x0100_0000_01b3))
}

/// Maps `name` to a card bucket ID for a `buckets`-row embedding table:
/// - `name.is_empty()` -> `0` (padding / no card).
/// - `buckets <= 4096` -> exact legacy `1 + (fnv1a_64(name) % (buckets - 1))`.
/// - `buckets == 32768` -> `1..=16483` exact canonical index in `card_registry_32k.txt` (0% collisions),
///   else `24577 + (fnv1a_64(name) % (32768 - 24577))` (`24577..=32767`).
#[inline]
pub fn card_id_for_buckets(name: &str, buckets: usize) -> u32 {
    if name.is_empty() {
        return 0;
    }
    let b = buckets.max(2);
    if b == BUCKETS_32K {
        if let Some(&id) = registry_32k().get(name) {
            return id;
        }
        let span = (BUCKETS_32K as u64) - (REGISTRY_32K_FALLBACK_START as u64);
        return REGISTRY_32K_FALLBACK_START + (fnv1a_64(name) % span) as u32;
    }
    1 + (fnv1a_64(name) % (b as u64 - 1)) as u32
}

/// A card name's legacy 4096-table bucket: FNV-1a of the name, `1..BUCKETS` (`0` if empty)
#[inline]
pub fn card_id(name: &str) -> u32 {
    if name.is_empty() {
        return 0;
    }
    1 + (fnv1a_64(name) % (BUCKETS as u64 - 1)) as u32
}

const KEYWORDS: [AbilityDef; 13] = [
    AbilityDef::FlyingAbility,
    AbilityDef::TrampleAbility,
    AbilityDef::DeathtouchAbility,
    AbilityDef::LifelinkAbility,
    AbilityDef::FirstStrikeAbility,
    AbilityDef::DoubleStrikeAbility,
    AbilityDef::HasteAbility,
    AbilityDef::VigilanceAbility,
    AbilityDef::ReachAbility,
    AbilityDef::MenaceAbility,
    AbilityDef::DefenderAbility,
    AbilityDef::HexproofAbility,
    AbilityDef::IndestructibleAbility,
];

const KEYWORD_COUNTERS: [&str; 13] = [
    "flying",
    "trample",
    "deathtouch",
    "lifelink",
    "first strike",
    "double strike",
    "haste",
    "vigilance",
    "reach",
    "menace",
    "",
    "hexproof",
    "indestructible",
];

fn keyword_index(a: &AbilityDef) -> Option<usize> {
    KEYWORDS.iter().position(|k| k == a)
}

/// Pre-scanned continuous-effect summary for a single `Game` snapshot so `entity` / `global` skip redundant
/// `O(|battlefield|)` layer scans when no static grants, ability removals, color overrides, or P/T statics exist.
#[derive(Clone, Copy)]
struct BoardLayerFlags {
    may_grant_mask: u16,
    may_lose: bool,
    simple_colors: bool,
    simple_pt_board: bool,
    avail_mana: [u32; 2],
    crew_power: [i32; 2],
    saddle_power: [i32; 2],
}

impl BoardLayerFlags {
    fn scan(game: &Game) -> Self {
        let mut flags = Self {
            may_grant_mask: 0,
            may_lose: !game.lost_until_eot.is_empty() || !game.lost_until_turn_of.is_empty(),
            simple_colors: game.color_overrides.is_empty(),
            simple_pt_board: game.base_pt_until_eot.is_empty() && game.base_pt_sets.is_empty(),
            avail_mana: [
                game.players.first().map_or(0, |p| p.mana_pool.total()),
                game.players.get(1).map_or(0, |p| p.mana_pool.total()),
            ],
            crew_power: [0, 0],
            saddle_power: [0, 0],
        };
        if !game.card_statics.is_empty() {
            flags.may_grant_mask = 0x1fff;
            flags.may_lose = true;
            flags.simple_pt_board = false;
        }
        fn scan_effect(e: &EffectDef, flags: &mut BoardLayerFlags) {
            match e {
                EffectDef::ConditionalContinuousEffect { effect, .. } => scan_effect(effect, flags),
                EffectDef::CardStatic { .. } => {
                    flags.may_grant_mask = 0x1fff;
                    flags.may_lose = true;
                    flags.simple_pt_board = false;
                }
                EffectDef::LeylineOfTheGuildpactEffect => {
                    flags.simple_colors = false;
                }
                EffectDef::LoseAllAbilitiesAttachedEffect
                | EffectDef::LoseAbilityAttachedEffect { .. }
                | EffectDef::CreaturesCantGetOrHaveAbilityEffect { .. } => {
                    flags.may_lose = true;
                }
                EffectDef::GainAbilityAllEffect { ability, .. }
                | EffectDef::GainAbilityControlledEffect { ability, .. }
                | EffectDef::GainAbilitySourceEffect { ability, .. }
                | EffectDef::GainAbilityAttachedEffect { ability } => {
                    if let Some(ki) = keyword_index(ability) {
                        flags.may_grant_mask |= 1 << ki;
                    }
                    if let AbilityDef::SimpleStaticAbility { effects, .. } = &**ability {
                        flags.simple_pt_board = false;
                        for ge in effects {
                            scan_effect(ge, flags);
                        }
                    }
                }
                _ => {
                    flags.simple_pt_board = false;
                }
            }
        }
        for g in game.grants.iter() {
            if let Some(ki) = keyword_index(&g.ability) {
                flags.may_grant_mask |= 1 << ki;
            }
            if let AbilityDef::SimpleStaticAbility { effects, .. } = &g.ability {
                for e in effects {
                    scan_effect(e, &mut flags);
                }
            }
        }
        for &src in game.battlefield.iter().chain(game.command.iter()) {
            let s = game.obj(src);
            if s.lost_abilities.is_some() {
                flags.may_lose = true;
            }
            if !s.counters.is_empty() && s.def.has_subtype("Equipment") && s.counter("hone") != 0 {
                flags.simple_pt_board = false;
            }
            for a in &s.def.abilities {
                if let AbilityDef::SimpleStaticAbility { effects, .. } = a {
                    for e in effects {
                        scan_effect(e, &mut flags);
                    }
                }
            }
        }
        for &src in game.battlefield.iter() {
            let s = game.obj(src);
            if s.controller < 2 && !s.tapped {
                let is_cr = s.is(CardType::Creature);
                if !is_cr || !s.sick || flags.has_keyword(game, src, s, 6, &AbilityDef::HasteAbility) {
                    let y = s.def.abilities.iter().map(crate::policy::single_mana_yield).max().unwrap_or(0);
                    flags.avail_mana[s.controller] += y;
                }
                if is_cr {
                    let (p, t) = flags.creature_pt(game, src, s);
                    let cp = if game.has_ability(src, &AbilityDef::CrewSaddleWithToughnessAbility) { t } else { p };
                    if cp > 0 {
                        flags.crew_power[s.controller] += cp;
                    }
                    if p > 0 {
                        flags.saddle_power[s.controller] += p;
                    }
                }
            }
        }
        flags
    }

    #[inline]
    fn has_keyword(&self, game: &Game, id: ObjId, o: &playmat_engine::state::Obj, ki: usize, k: &AbilityDef) -> bool {
        if !self.may_lose && o.lost_abilities.is_none() {
            if o.has(k) {
                return true;
            }
            if o.lost_all == 0 {
                let kc = KEYWORD_COUNTERS[ki];
                if (!o.counters.is_empty() && !kc.is_empty() && o.counter(kc) > 0) || (ki == 9 && o.suspected()) {
                    return true;
                }
            }
            if (self.may_grant_mask & (1 << ki)) == 0 {
                return false;
            }
        }
        game.has_ability(id, k)
    }

    #[inline]
    fn creature_pt(&self, game: &Game, id: ObjId, o: &playmat_engine::state::Obj) -> (i32, i32) {
        if self.simple_pt_board && !o.phased_out && o.becomes_base.is_none() && o.base_pt.is_none() {
            let counters = if o.counters.is_empty() { 0 } else { o.counter("+1/+1") - o.counter("-1/-1") };
            let (mut p, mut t) = (o.def.power + counters, o.def.toughness + counters);
            if !game.boosts.is_empty() {
                let mut switched = false;
                for b in game.boosts.iter() {
                    if b.target == id && b.zcc == o.zcc {
                        p += b.power;
                        t += b.toughness;
                        switched ^= b.switch;
                    }
                }
                if switched {
                    (p, t) = (t, p);
                }
            }
            return (p, t);
        }
        game.power_toughness(id)
    }
}

#[inline]
fn encode_mana_cost_tail(def: &CardDef, f: &mut [f32; ENT_F]) {
    let cost = def.printed();
    for ci in 0..5 {
        f[49 + ci] = cost.symbols_of(Color::ALL[ci]) as f32 / 4.0;
    }
    f[54] = cost.colorless as f32 / 4.0;
    f[55] = (cost.generic + cost.snow) as f32 / 8.0;
}

#[inline]
fn is_ward_or_prot(a: &AbilityDef) -> bool {
    matches!(
        a,
        AbilityDef::WardAbility { .. }
            | AbilityDef::ProtectionAbility { .. }
            | AbilityDef::ProtectionFromColorAbility { .. }
            | AbilityDef::ShroudAbility
            | AbilityDef::HexproofFromAbility { .. }
    )
}

#[inline]
fn is_prowess_or_unblockable(a: &AbilityDef) -> bool {
    match a {
        AbilityDef::CantBeBlockedSourceAbility
        | AbilityDef::CantBeBlockedByAbility { .. }
        | AbilityDef::DauntAbility
        | AbilityDef::IslandwalkAbility
        | AbilityDef::PlainswalkAbility
        | AbilityDef::SwampwalkAbility
        | AbilityDef::MountainwalkAbility
        | AbilityDef::ForestwalkAbility => true,
        AbilityDef::TriggeredAbility { rule, .. } => {
            let r = rule.as_bytes();
            r.windows(7).any(|w| w.eq_ignore_ascii_case(b"prowess"))
        }
        _ => false,
    }
}

#[inline]
fn extra_evasion_protection_def(def: &CardDef) -> f32 {
    let wp = def.abilities.iter().any(is_ward_or_prot);
    let pu = def.abilities.iter().any(is_prowess_or_unblockable);
    0.5 * (wp as u8 as f32) + 0.5 * (pu as u8 as f32)
}

#[inline]
fn extra_evasion_protection_obj(game: &Game, id: ObjId, o: &playmat_engine::state::Obj) -> f32 {
    if o.zone == Zone::Battlefield && o.lost_all != 0 {
        return 0.0;
    }
    let mut wp = o.def.abilities.iter().any(is_ward_or_prot);
    let mut pu = o.def.abilities.iter().any(is_prowess_or_unblockable);
    if o.zone == Zone::Battlefield && (!wp || !pu) {
        for g in game.grants.iter() {
            if g.target == id && g.zcc == o.zcc {
                wp |= is_ward_or_prot(&g.ability);
                pu |= is_prowess_or_unblockable(&g.ability);
            }
        }
    }
    0.5 * (wp as u8 as f32) + 0.5 * (pu as u8 as f32)
}

#[inline]
fn can_activate_permanent_now(
    game: &Game,
    seat: Seat,
    id: ObjId,
    o: &playmat_engine::state::Obj,
    playable: &[ObjId],
    flags: &BoardLayerFlags,
) -> bool {
    if o.zone != Zone::Battlefield || o.lost_all != 0 || o.lost_abilities.is_some() {
        return false;
    }
    if o.controller == seat && !playable.is_empty() && game.priority == Some(seat) {
        return playable.contains(&id);
    }
    let ctrl = o.controller.min(1);
    let avail = flags.avail_mana[ctrl];
    let can_tap = !o.tapped
        && (!o.is(CardType::Creature) || !o.sick || flags.has_keyword(game, id, o, 6, &AbilityDef::HasteAbility));
    let sorcery_ok =
        game.active == Some(o.controller) && game.step.is_some_and(|s| s.is_main()) && game.stack.is_empty();
    let max_loyalty = if game.players.get(ctrl).and_then(|p| p.loyalty_twice_turn) == Some(game.turn) { 2 } else { 1 };
    for a in &o.def.abilities {
        if a.mana().is_some() || a.from_hand() || a.from_graveyard() {
            continue;
        }
        let Some((_, _, _, costs, sorcery)) = a.activated() else {
            continue;
        };
        if sorcery && !sorcery_ok {
            continue;
        }
        if matches!(a, AbilityDef::LoyaltyAbility { .. }) && o.loyalty_used >= max_loyalty {
            continue;
        }
        let mut ok = true;
        for c in costs {
            match c {
                CostDef::TapSourceCost | CostDef::ExertSourceCost if !can_tap => {
                    ok = false;
                    break;
                }
                CostDef::PayLoyaltyCost { amount } if *amount < 0 && o.counter("loyalty") + *amount < 0 => {
                    ok = false;
                    break;
                }
                CostDef::ManaCost { cost } => {
                    if let Ok(mc) = ManaCost::parse(cost) {
                        if avail < mc.mana_value() {
                            ok = false;
                            break;
                        }
                    }
                }
                CostDef::CrewCost { value } => {
                    let self_cp = if o.is(CardType::Creature) && !o.tapped {
                        let (p, t) = flags.creature_pt(game, id, o);
                        (if game.has_ability(id, &AbilityDef::CrewSaddleWithToughnessAbility) { t } else { p }).max(0)
                    } else {
                        0
                    };
                    if flags.crew_power[ctrl] - self_cp < *value {
                        ok = false;
                        break;
                    }
                }
                CostDef::SaddleCost { value } => {
                    let self_sp = if o.is(CardType::Creature) && !o.tapped {
                        flags.creature_pt(game, id, o).0.max(0)
                    } else {
                        0
                    };
                    if flags.saddle_power[ctrl] - self_sp < *value {
                        ok = false;
                        break;
                    }
                }
                _ => {}
            }
        }
        if ok {
            return true;
        }
    }
    false
}

#[inline]
fn produced_mana_wubrgc(def: &CardDef) -> [f32; 6] {
    let mut out = [0.0f32; 6];
    for ab in &def.abilities {
        match ab {
            AbilityDef::AnyColorManaAbility { amount, .. } => {
                let v = (*amount as f32 / 2.0).min(2.0);
                for slot in out.iter_mut().take(5) {
                    *slot = slot.max(v);
                }
            }
            AbilityDef::ActivateIfConditionAnyColorManaAbility { .. }
            | AbilityDef::NykthosShrineToNyxManaAbility { .. } => {
                for slot in out.iter_mut().take(5) {
                    *slot = slot.max(0.5);
                }
            }
            other => {
                if let Some(m) = other.mana() {
                    for ci in 0..5 {
                        if m.colored[ci] > 0 {
                            out[ci] = out[ci].max((m.colored[ci] as f32 / 2.0).min(2.0));
                        }
                    }
                    if m.colorless > 0 {
                        out[5] = out[5].max((m.colorless as f32 / 2.0).min(2.0));
                    }
                }
            }
        }
    }
    out
}

#[inline]
fn is_sac_mana_or_fetch_def(def: &CardDef) -> bool {
    for ab in &def.abilities {
        if let Some((_, _, _, costs, _)) = ab.activated() {
            if costs.iter().any(|c| matches!(c, CostDef::SacrificeSourceCost))
                && (ab.mana().is_some() || def.types.contains(&CardType::Land))
            {
                return true;
            }
        }
    }
    false
}

#[inline]
fn crew_or_saddle_need_def(def: &CardDef) -> i32 {
    def.abilities
        .iter()
        .filter_map(|a| a.activated())
        .flat_map(|(_, _, _, costs, _)| costs.iter())
        .filter_map(|c| match c {
            CostDef::CrewCost { value } | CostDef::SaddleCost { value } => Some(*value),
            _ => None,
        })
        .min()
        .unwrap_or(0)
}

#[inline]
fn enters_tapped_hint_def(def: &CardDef) -> f32 {
    let mut cond = false;
    for ab in &def.abilities {
        if ab.is_enters_tapped() {
            return 1.0;
        }
        if let AbilityDef::AsEntersBattlefieldAbility { rule, .. } = ab {
            if rule.to_ascii_lowercase().contains("tapped") {
                cond = true;
            }
        }
    }
    if cond { 0.5 } else { 0.0 }
}

#[inline]
fn alt_cast_info_def(def: &CardDef, o: Option<&playmat_engine::state::Obj>) -> (bool, f32) {
    if let Some(obj) = o {
        if obj.play_free {
            return (true, 0.0);
        }
        if let Some(pc) = obj.play_cost.as_ref() {
            return (true, (pc.mana_value() as f32 / 6.0).min(2.0));
        }
    }
    let mut has = false;
    let mut best_mv = u32::MAX;
    if let Some(adv) = def.adventure.as_ref() {
        has = true;
        best_mv = best_mv.min(adv.mana_value());
    }
    if let Some(back) = def.back.as_ref() {
        has = true;
        best_mv = best_mv.min(back.mana_value());
    }
    for ab in &def.abilities {
        match ab {
            AbilityDef::FlashbackAbility { cost, .. }
            | AbilityDef::HarmonizeAbility { cost, .. }
            | AbilityDef::EscapeAbility { cost, .. }
            | AbilityDef::MayhemAbility { cost, .. }
            | AbilityDef::WarpAbility { cost, .. } => {
                has = true;
                if let Ok(mc) = ManaCost::parse(cost) {
                    best_mv = best_mv.min(mc.mana_value());
                }
            }
            other if other.from_graveyard() || other.from_hand() => {
                has = true;
                if let Some((_, _, _, costs, _)) = other.activated() {
                    let mut mv = 0u32;
                    for c in costs {
                        if let CostDef::ManaCost { cost } = c {
                            if let Ok(mc) = ManaCost::parse(cost) {
                                mv += mc.mana_value();
                            }
                        }
                    }
                    best_mv = best_mv.min(mv);
                }
            }
            _ => {}
        }
    }
    let mv_f = if best_mv < u32::MAX { (best_mv as f32 / 6.0).min(2.0) } else { 0.0 };
    (has, mv_f)
}

#[inline]
fn is_scaling_or_engine_def(def: &CardDef) -> bool {
    for ab in &def.abilities {
        match ab {
            AbilityDef::TriggeredAbility { .. } => return true,
            AbilityDef::SimpleStaticAbility { effects, .. }
                if effects.iter().any(|e| {
                    matches!(
                        e,
                        EffectDef::PlayLandsFromGraveyardControllerEffect | EffectDef::CardStatic { .. }
                    )
                }) =>
            {
                return true;
            }
            _ => {}
        }
    }
    false
}

#[inline]
fn encode_entity_v6_tail_def(def: &CardDef, o: Option<&playmat_engine::state::Obj>, f: &mut [f32; ENT_F]) {
    let prod = produced_mana_wubrgc(def);
    f[65..71].copy_from_slice(&prod);
    f[71] = is_sac_mana_or_fetch_def(def) as u8 as f32;
    let need = crew_or_saddle_need_def(def);
    f[72] = (need.max(0) as f32 / 6.0).min(2.0);
    f[73] = enters_tapped_hint_def(def);
    let (has_alt, alt_mv) = alt_cast_info_def(def, o);
    f[76] = has_alt as u8 as f32;
    f[77] = alt_mv;
    f[78] = is_scaling_or_engine_def(def) as u8 as f32;
}

/// An object's features from `seat`'s side (`hidden`: a card the seat can't see, for the critic only)
pub fn entity(game: &Game, seat: Seat, id: ObjId, playable: &[ObjId], hidden: bool) -> [f32; ENT_F] {
    let flags = BoardLayerFlags::scan(game);
    entity_with_flags(game, seat, id, playable, hidden, &flags, 1)
}

fn entity_with_flags(
    game: &Game,
    seat: Seat,
    id: ObjId,
    playable: &[ObjId],
    hidden: bool,
    flags: &BoardLayerFlags,
    group_count: usize,
) -> [f32; ENT_F] {
    let mut f = [0f32; ENT_F];
    let o = game.obj(id);
    let on_field = o.zone == Zone::Battlefield;
    f[0] = (o.controller == seat) as u8 as f32;
    match o.zone {
        Zone::Hand => f[1] = 1.0,
        Zone::Battlefield => f[2] = 1.0,
        Zone::Stack => f[3] = 1.0,
        Zone::Graveyard => f[4] = 1.0,
        _ => f[5] = 1.0,
    }
    f[6] = hidden as u8 as f32;
    let def = &o.def;
    let has_t = |t: CardType| if on_field { o.is(t) } else { def.types.contains(&t) };
    for (i, t) in [
        CardType::Artifact,
        CardType::Creature,
        CardType::Enchantment,
        CardType::Instant,
        CardType::Land,
        CardType::Planeswalker,
        CardType::Sorcery,
        CardType::Battle,
    ]
    .into_iter()
    .enumerate()
    {
        f[7 + i] = has_t(t) as u8 as f32;
    }
    f[15] = o.token as u8 as f32;
    f[16] = def.mana_value() as f32 / 5.0;
    let is_veh = def.subtypes.iter().any(|s| s == "Vehicle");
    let (p, t) = if on_field && (f[8] != 0.0 || is_veh) {
        flags.creature_pt(game, id, o)
    } else {
        (def.power, def.toughness)
    };
    f[17] = p as f32 / 5.0;
    f[18] = t as f32 / 5.0;
    f[19] = o.damage as f32 / 5.0;
    f[20] = o.tapped as u8 as f32;
    f[21] = (on_field && o.sick) as u8 as f32;
    f[22] = o.attacking.is_some() as u8 as f32;
    f[23] = !o.blocking.is_empty() as u8 as f32;
    f[24] = o.blocked as u8 as f32;
    let mut p1p1_total = 0i32;
    for (name, n) in &o.counters {
        match name.as_str() {
            "+1/+1" => p1p1_total += *n,
            "loyalty" => f[26] += *n as f32 / 5.0,
            _ => f[27] += *n as f32 / 3.0,
        }
    }
    if p1p1_total > 0 {
        f[25] = ((1.0 + p1p1_total as f32).sln() / 4.0f32.sln()).min(4.0);
    }
    let mut mark_color = |c: Color| {
        let i = match c {
            Color::W => 0,
            Color::U => 1,
            Color::B => 2,
            Color::R => 3,
            Color::G => 4,
        };
        f[28 + i] = 1.0;
    };
    if on_field && !flags.simple_colors {
        for c in game.colors(id) {
            mark_color(c);
        }
    } else {
        for &c in &def.colors {
            mark_color(c);
        }
    }
    for (i, k) in KEYWORDS.iter().enumerate() {
        f[33 + i] =
            if on_field { flags.has_keyword(game, id, o, i, k) } else { def.abilities.contains(k) } as u8 as f32;
    }
    f[46] = def.abilities.contains(&AbilityDef::FlashAbility) as u8 as f32;
    f[47] = playable.contains(&id) as u8 as f32;
    f[48] = def.subtypes.iter().any(|s| s == "Aura" || s == "Equipment") as u8 as f32;

    // Obs-v5 entity features [49..65]
    encode_mana_cost_tail(def, &mut f);
    f[61] = (group_count.max(1) as f32 / 4.0).clamp(0.0, 4.0);
    f[62] = (on_field && o.entered_turn == game.turn) as u8 as f32;
    f[63] = can_activate_permanent_now(game, seat, id, o, playable, flags) as u8 as f32;
    f[64] = extra_evasion_protection_obj(game, id, o);

    // Obs-v6 entity features [65..81]
    encode_entity_v6_tail_def(def, Some(o), &mut f);
    if on_field {
        let saga_max = def
            .abilities
            .iter()
            .find_map(|ab| match ab {
                AbilityDef::SagaAbility { max, .. } => Some(*max),
                _ => None,
            })
            .unwrap_or(0);
        if saga_max > 0 {
            f[74] = (o.counter("lore").max(0) as f32 / saga_max.max(1) as f32).min(2.0);
        } else {
            let prog = o.counter("time").max(0) + o.counter("level").max(0) + o.counter("quest").max(0);
            if prog > 0 {
                f[74] = (prog as f32 / 4.0).min(2.0);
            }
        }
        if f[12] != 0.0 && o.loyalty_used == 0 {
            let loy = o.counter("loyalty");
            let ult_ready = def.abilities.iter().any(|ab| {
                matches!(ab, AbilityDef::LoyaltyAbility { .. })
                    && ab.activated().is_some_and(|(_, _, _, costs, _)| {
                        costs.iter().any(|c| matches!(c, CostDef::PayLoyaltyCost { amount } if *amount <= -3 && loy + *amount >= 0))
                    })
            });
            f[75] = if ult_ready { 1.0 } else { 0.5 };
        }
        f[79] = (o.chosen_type.is_some() || o.chosen_name.is_some()) as u8 as f32;
        if o.attacking.is_some() && f[8] != 0.0 {
            let atk_p = p.max(0);
            let proj = if !o.blocked {
                atk_p
            } else if f[35] != 0.0 {
                // Trample (+ Deathtouch): subtract lethal damage assigned to blockers blocking `id`
                let deathtouch = f[34] != 0.0;
                let mut absorb = 0i32;
                for &bid in game.battlefield.iter() {
                    let bo = game.obj(bid);
                    if bo.blocking.contains(&id) {
                        if deathtouch {
                            absorb += 1;
                        } else {
                            let bt = flags.creature_pt(game, bid, bo).1 - bo.damage;
                            absorb += bt.max(1);
                        }
                    }
                }
                (atk_p - absorb).max(0)
            } else {
                0
            };
            f[80] = (proj as f32 / 10.0).clamp(0.0, 2.0);
        }
    }
    f
}

/// Features for a distinct stack item (spell or activated/triggered ability on the stack).
/// Always encodes `Zone::Stack` (`f[3] = 1.0`) and `s.controller == seat` even when `s.card` is on the battlefield.
fn stack_entity(
    game: &Game,
    seat: Seat,
    s: &StackItem,
    pos_from_top: usize,
    buckets: usize,
) -> ([f32; ENT_F], u32) {
    let mut f = [0f32; ENT_F];
    let opp = game.opponent(seat);
    let o = game.obj(s.card);
    let def = s.def.as_deref().unwrap_or(&o.def);
    f[0] = (s.controller == seat) as u8 as f32;
    f[3] = 1.0; // Zone::Stack
    for (i, t) in [
        CardType::Artifact,
        CardType::Creature,
        CardType::Enchantment,
        CardType::Instant,
        CardType::Land,
        CardType::Planeswalker,
        CardType::Sorcery,
        CardType::Battle,
    ]
    .into_iter()
    .enumerate()
    {
        f[7 + i] = def.types.contains(&t) as u8 as f32;
    }
    f[15] = (s.ability.is_some()) as u8 as f32; // distinguish triggered/activated ability vs spell on stack
    f[16] = def.mana_value() as f32 / 5.0;
    f[17] = def.power as f32 / 5.0;
    f[18] = def.toughness as f32 / 5.0;
    for c in &def.colors {
        let i = match c {
            Color::W => 0,
            Color::U => 1,
            Color::B => 2,
            Color::R => 3,
            Color::G => 4,
        };
        f[28 + i] = 1.0;
    }
    for (i, k) in KEYWORDS.iter().enumerate() {
        f[33 + i] = def.abilities.contains(k) as u8 as f32;
    }
    f[46] = def.abilities.contains(&AbilityDef::FlashAbility) as u8 as f32;
    f[48] = def.subtypes.iter().any(|sub| sub == "Aura" || sub == "Equipment") as u8 as f32;

    // Obs-v5 stack entity features [49..65]
    encode_mana_cost_tail(def, &mut f);
    f[56] = 1.0 / (1.0 + pos_from_top as f32);
    f[57] = (pos_from_top == 0) as u8 as f32;
    let targets_seat = |who: Seat| {
        s.targets.iter().flatten().any(|t| match *t {
            Target::Player(p) => p == who,
            Target::Obj(oid) => (oid.0 as usize) < game.objs.len() && game.obj(oid).controller == who,
        })
    };
    f[58] = targets_seat(seat) as u8 as f32;
    f[59] = targets_seat(opp) as u8 as f32;
    f[60] = (s.x.max(0) as f32 / 6.0).clamp(0.0, 1.0);
    f[61] = 0.25;
    f[64] = extra_evasion_protection_def(def);

    // Obs-v6 stack entity features [65..81]
    encode_entity_v6_tail_def(def, None, &mut f);
    (f, card_id_for_buckets(&def.name, buckets))
}

fn step_index(s: Option<Step>) -> usize {
    match s {
        Some(Step::Untap) => 0,
        Some(Step::Upkeep) => 1,
        Some(Step::Draw) => 2,
        Some(Step::PrecombatMain) => 3,
        Some(Step::BeginCombat) => 4,
        Some(Step::DeclareAttackers) => 5,
        Some(Step::DeclareBlockers) => 6,
        Some(Step::FirstCombatDamage) => 7,
        Some(Step::CombatDamage) => 8,
        Some(Step::EndCombat) => 9,
        Some(Step::PostcombatMain) => 10,
        Some(Step::EndTurn) => 11,
        Some(Step::Cleanup) | None => 12,
    }
}

/// The question's kind, 0..13
pub fn query_index(q: &Query) -> usize {
    match q {
        Query::Priority { .. } => 0,
        Query::PlayMana { .. } => 1,
        Query::Target { .. } => 2,
        Query::Attackers { .. } => 3,
        Query::Blockers { .. } => 4,
        Query::BlockTarget { .. } => 5,
        Query::Cards { .. } => 6,
        Query::MultiAmount { .. } => 7,
        Query::ChooseAbility { .. } => 8,
        Query::PickTrigger { .. } => 9,
        Query::YesNo { .. } => 10,
        Query::ChooseMode { .. } | Query::Amount { .. } => 11,
        Query::Choice { .. } => 12,
    }
}

/// Untapped mana sources on the battlefield for `seat` by `(W, U, B, R, G, C)`, scaled by `/ 3.0`.
/// Reads only public battlefield state (zero hidden info leak).
fn untapped_mana_sources(game: &Game, seat: Seat, flags: &BoardLayerFlags) -> [f32; 6] {
    let mut out = [0f32; 6];
    for &id in game.battlefield.iter() {
        let o = game.obj(id);
        if o.controller != seat || o.tapped {
            continue;
        }
        if o.is(CardType::Creature) && o.sick && !flags.has_keyword(game, id, o, 6, &AbilityDef::HasteAbility) {
            continue;
        }
        let mut can = [false; 6];
        for ab in &o.def.abilities {
            if let Some(m) = ab.mana() {
                for ci in 0..5 {
                    if m.colored[ci] > 0 {
                        can[ci] = true;
                    }
                }
                if m.colorless > 0 {
                    can[5] = true;
                }
            }
        }
        for ci in 0..6 {
            if can[ci] {
                out[ci] += 1.0 / 3.0;
            }
        }
    }
    out
}

/// Unblocked attacking creature power controlled by `attacker` divided by `defender` life, capped at 2.0.
fn unblocked_clock(game: &Game, attacker: Seat, defender: Seat, flags: &BoardLayerFlags) -> f32 {
    let mut p = 0i32;
    for &id in game.battlefield.iter() {
        let o = game.obj(id);
        if o.controller == attacker && o.attacking.is_some() && !o.blocked && o.is(CardType::Creature) {
            p += flags.creature_pt(game, id, o).0.max(0);
        }
    }
    let life = game.player(defender).life.max(1) as f32;
    (p as f32 / life).min(2.0)
}

/// The global features (`0..65` v1 compatible prefix, `65..81` v2 tactical additions)
pub fn global(game: &Game, seat: Seat, q: &Query) -> Vec<f32> {
    let flags = BoardLayerFlags::scan(game);
    global_with_flags(game, seat, q, &flags)
}

fn global_with_flags(game: &Game, seat: Seat, q: &Query, flags: &BoardLayerFlags) -> Vec<f32> {
    let mut g = Vec::with_capacity(GLOB_F);
    g.extend(fitted::features(game, seat).iter().map(|v| *v as f32));
    let opp = game.opponent(seat);
    // the fitted score's hand feature compares mana values in both hands: the opponent's is hidden, so only the
    // seat's own here
    g[16] = game.player(seat).hand.iter().map(|id| game.obj(*id).def.mana_value() as f32).sum::<f32>() / 10.0;
    let (mut seat_untapped_n, mut seat_total_n, mut opp_untapped_n, mut opp_total_n) = (0usize, 0usize, 0usize, 0usize);
    for &id in game.battlefield.iter() {
        let o = game.obj(id);
        if o.is(CardType::Land) {
            if o.controller == seat {
                seat_total_n += 1;
                if !o.tapped {
                    seat_untapped_n += 1;
                }
            } else if o.controller == opp {
                opp_total_n += 1;
                if !o.tapped {
                    opp_untapped_n += 1;
                }
            }
        }
    }
    let seat_untapped = seat_untapped_n as f32;
    let seat_total = seat_total_n as f32;
    let opp_untapped = opp_untapped_n as f32;
    let opp_total = opp_total_n as f32;
    let poison = |s: Seat| game.player(s).counters.iter().filter(|(n, _)| n == "poison").map(|(_, v)| *v).sum::<i32>();
    let (me, them) = (game.player(seat), game.player(opp));
    let pool = |s: Seat| game.player(s).mana_pool.total() as f32;
    g.extend([
        game.turn as f32 / 10.0,
        me.life as f32 / 20.0,
        them.life as f32 / 20.0,
        me.hand.len() as f32 / 7.0,
        them.hand.len() as f32 / 7.0,
        me.library.len() as f32 / 40.0,
        them.library.len() as f32 / 40.0,
        me.graveyard.len() as f32 / 10.0,
        them.graveyard.len() as f32 / 10.0,
        seat_untapped / 5.0,
        opp_untapped / 5.0,
        seat_total / 5.0,
        opp_total / 5.0,
        me.lands_played as f32,
        (game.active == Some(seat)) as u8 as f32,
        (game.priority == Some(seat)) as u8 as f32,
        game.stack.len() as f32 / 3.0,
        game.stack.last().is_some_and(|s| s.controller != seat) as u8 as f32,
        poison(seat) as f32 / 10.0,
        poison(opp) as f32 / 10.0,
        pool(seat) / 3.0,
        game.exile.len() as f32 / 10.0,
    ]);
    let mut step = [0f32; 13];
    step[step_index(game.step)] = 1.0;
    g.extend(step);
    let mut kind = [0f32; 13];
    kind[query_index(q)] = 1.0;
    g.extend(kind);
    debug_assert_eq!(g.len(), GLOB_F_V1);

    // Obs v2 additions (indices 65..81)
    g.extend(untapped_mana_sources(game, seat, flags));
    g.extend(untapped_mana_sources(game, opp, flags));
    g.push(unblocked_clock(game, opp, seat, flags));
    g.push(unblocked_clock(game, seat, opp, flags));
    let top_targets_me = game.stack.last().is_some_and(|s| {
        s.targets.iter().flatten().any(|t| match *t {
            Target::Player(p) => p == seat,
            Target::Obj(oid) => (oid.0 as usize) < game.objs.len() && game.obj(oid).controller == seat,
        })
    });
    let top_is_spell = game.stack.last().is_some_and(|s| s.ability.is_none());
    g.push(top_targets_me as u8 as f32);
    g.push(top_is_spell as u8 as f32);
    debug_assert_eq!(g.len(), GLOB_F_V2);

    // Obs v3 opponent archetype / decklist conditioning (indices 81..89):
    // Strictly computed from legally visible opponent cards (battlefield, graveyard, stack, face-up exile)
    // so there is zero hidden-information leakage in Bo1, and ready for open-decklist Bo3 conditioning.
    g.extend(opponent_archetype_features(game, seat));
    debug_assert_eq!(g.len(), GLOB_F_V3);

    // Obs v4 public pass/action-history & tempo features (indices 89..97):
    // Strictly public game state (zero hidden-information leakage).
    let opp_draw_go = (game.active != Some(opp)
        && opp_untapped >= 2.0
        && them.spells_cast_last_turn == 0
        && !them.hand.is_empty()) as u8 as f32;
    let opp_open_frac = if opp_total > 0.0 { opp_untapped / opp_total } else { 0.0 };
    let tempo_life = (((them.life_lost + them.life_lost_last_turn) - (me.life_lost + me.life_lost_last_turn)) as f32 / 10.0).clamp(-2.0, 2.0);
    g.extend([
        (me.spells_cast as f32 / 3.0).min(2.0),
        (them.spells_cast as f32 / 3.0).min(2.0),
        (them.spells_cast_last_turn as f32 / 3.0).min(2.0),
        (them.expended as f32 / 6.0).min(2.0),
        (me.expended as f32 / 6.0).min(2.0),
        opp_draw_go,
        opp_open_frac,
        tempo_life,
    ]);
    debug_assert_eq!(g.len(), GLOB_F_V4);

    // Obs v5 additions (indices 97..113): floating mana pool [W,U,B,R,G,C], graveyard type counts, stack depth, opp floating mana
    for &mc in &me.mana_pool.colored {
        g.push(mc as f32 / 4.0);
    }
    g.push(me.mana_pool.colorless as f32 / 4.0);
    let gy_counts = |gy: &[ObjId]| -> [f32; 4] {
        let (mut cr, mut is_cnt, mut ld, mut ot) = (0u32, 0u32, 0u32, 0u32);
        for &gid in gy {
            let types = &game.obj(gid).def.types;
            if types.contains(&CardType::Creature) {
                cr += 1;
            } else if types.contains(&CardType::Instant) || types.contains(&CardType::Sorcery) {
                is_cnt += 1;
            } else if types.contains(&CardType::Land) {
                ld += 1;
            } else {
                ot += 1;
            }
        }
        [cr as f32 / 8.0, is_cnt as f32 / 8.0, ld as f32 / 8.0, ot as f32 / 8.0]
    };
    g.extend(gy_counts(&me.graveyard));
    g.extend(gy_counts(&them.graveyard));
    g.push((game.stack.len() as f32 / 6.0).clamp(0.0, 1.0));
    g.push((them.mana_pool.total() as f32 / 6.0).clamp(0.0, 1.0));
    debug_assert_eq!(g.len(), GLOB_F_V5);

    // Obs v6 additions (indices 113..129): Big-Mana ramp, Delirium, GY reanimation/Vehicles, Crew, mid-resolve, clock
    encode_global_v6_tail(game, seat, opp, flags, &mut g);
    debug_assert_eq!(g.len(), GLOB_F);
    g
}

fn has_gy_land_permission(game: &Game, seat: Seat) -> bool {
    for &bid in game.battlefield.iter() {
        let bo = game.obj(bid);
        if bo.controller == seat && bo.lost_all == 0 && bo.lost_abilities.is_none() {
            for ab in &bo.def.abilities {
                if let AbilityDef::SimpleStaticAbility { effects, .. } = ab {
                    if effects.iter().any(|e| matches!(e, EffectDef::PlayLandsFromGraveyardControllerEffect)) {
                        return true;
                    }
                }
            }
        }
    }
    game.player(seat).graveyard.iter().any(|&id| game.obj(id).is(CardType::Land) && game.may_play_now(id, seat))
}

fn delirium_card_types(game: &Game, gy: &[ObjId]) -> u32 {
    let mut mask = 0u16;
    for &gid in gy {
        for &t in &game.obj(gid).def.types {
            let bit = match t {
                CardType::Artifact => 0,
                CardType::Creature => 1,
                CardType::Enchantment => 2,
                CardType::Instant => 3,
                CardType::Land => 4,
                CardType::Planeswalker => 5,
                CardType::Sorcery => 6,
                CardType::Kindred => 7,
                CardType::Battle => 8,
            };
            mask |= 1 << bit;
        }
    }
    mask.count_ones()
}

fn evasive_combat_clock(game: &Game, atk_seat: Seat, def_seat: Seat, flags: &BoardLayerFlags) -> f32 {
    let mut def_fly_reach = 0usize;
    let mut def_blockers = 0usize;
    for &id in game.battlefield.iter() {
        let o = game.obj(id);
        if o.controller == def_seat && !o.tapped && o.is(CardType::Creature) {
            def_blockers += 1;
            if flags.has_keyword(game, id, o, 0, &AbilityDef::FlyingAbility)
                || flags.has_keyword(game, id, o, 7, &AbilityDef::ReachAbility)
            {
                def_fly_reach += 1;
            }
        }
    }
    let mut fly_pows: Vec<i32> = Vec::new();
    let mut gnd_pows: Vec<i32> = Vec::new();
    let mut guaranteed = 0i32;
    for &id in game.battlefield.iter() {
        let o = game.obj(id);
        if o.controller != atk_seat || !o.is(CardType::Creature) {
            continue;
        }
        let can_atk = o.attacking.is_some()
            || (!o.tapped && (!o.sick || flags.has_keyword(game, id, o, 6, &AbilityDef::HasteAbility)));
        if !can_atk {
            continue;
        }
        let p = flags.creature_pt(game, id, o).0.max(0);
        if p == 0 {
            continue;
        }
        if o.attacking.is_some() && !o.blocked && matches!(
            game.step,
            Some(Step::DeclareBlockers | Step::FirstCombatDamage | Step::CombatDamage)
        ) {
            guaranteed += p;
            continue;
        }
        if flags.has_keyword(game, id, o, 0, &AbilityDef::FlyingAbility) {
            fly_pows.push(p);
        } else {
            gnd_pows.push(p);
        }
    }
    fly_pows.sort_unstable_by(|a, b| b.cmp(a));
    gnd_pows.sort_unstable_by(|a, b| b.cmp(a));
    let fly_through: i32 = fly_pows.iter().skip(def_fly_reach).sum();
    let rem_blk = def_blockers.saturating_sub(fly_pows.len().min(def_fly_reach));
    let gnd_through: i32 = gnd_pows.iter().skip(rem_blk).sum();
    let life = game.player(def_seat).life.max(1) as f32;
    ((guaranteed + fly_through + gnd_through) as f32 / life).min(2.0)
}

fn encode_global_v6_tail(game: &Game, seat: Seat, opp: Seat, flags: &BoardLayerFlags, g: &mut Vec<f32>) {
    let me = game.player(seat);
    let them = game.player(opp);
    let land_drops_rem = if game.active == Some(seat) {
        rules::lands_per_turn(game, seat).saturating_sub(me.lands_played)
    } else {
        0
    };
    let mut my_nonland_now = 0u32;
    let mut opp_nonland_now = 0u32;
    let mut my_next_ramp = 0u32;
    let mut my_sac_mana = 0u32;
    for &id in game.battlefield.iter() {
        let o = game.obj(id);
        let y = o.def.abilities.iter().map(crate::policy::single_mana_yield).max().unwrap_or(0);
        if y == 0 {
            continue;
        }
        let is_land = o.is(CardType::Land);
        let is_cr = o.is(CardType::Creature);
        let sick_no_haste = is_cr && o.sick && !flags.has_keyword(game, id, o, 6, &AbilityDef::HasteAbility);
        let nonland_bonus = if is_land { y.saturating_sub(1) } else { y };
        if o.controller == seat {
            if !o.tapped && !sick_no_haste {
                my_nonland_now += nonland_bonus;
            } else if !is_land {
                my_next_ramp += y;
            }
            if !is_land && is_sac_mana_or_fetch_def(&o.def) {
                my_sac_mana += y;
            }
        } else if o.controller == opp && !o.tapped && !sick_no_haste {
            opp_nonland_now += nonland_bonus;
        }
    }
    let best_gy_mv = me
        .graveyard
        .iter()
        .filter_map(|&gid| {
            let d = &game.obj(gid).def;
            (d.types.contains(&CardType::Creature) || d.subtypes.iter().any(|s| s == "Vehicle"))
                .then(|| d.mana_value())
        })
        .max()
        .unwrap_or(0);
    let gy_playable = me
        .graveyard
        .iter()
        .filter(|&&gid| {
            let d = &game.obj(gid).def;
            game.may_play_now(gid, seat)
                || d.abilities.iter().any(|ab| {
                    ab.from_graveyard()
                        || matches!(
                            ab,
                            AbilityDef::FlashbackAbility { .. }
                                | AbilityDef::HarmonizeAbility { .. }
                                | AbilityDef::EscapeAbility { .. }
                                | AbilityDef::MayhemAbility { .. }
                        )
                })
        })
        .count();
    let crew_active = game.crewing.is_some() as u8 as f32;
    let crew_def = game
        .crewing
        .as_ref()
        .map_or(0.0, |c| ((c.need - c.selected_power).max(0) as f32 / 6.0).min(2.0));
    let resolving_or_pending =
        (game.resolving.is_some() || game.moding.is_some() || !game.pending.is_empty()) as u8 as f32;
    let clock_diff =
        (evasive_combat_clock(game, seat, opp, flags) - evasive_combat_clock(game, opp, seat, flags)).clamp(-2.0, 2.0);
    g.extend([
        (land_drops_rem as f32 / 2.0).min(2.0),
        has_gy_land_permission(game, seat) as u8 as f32,
        (my_nonland_now as f32 / 5.0).min(2.0),
        (opp_nonland_now as f32 / 5.0).min(2.0),
        (my_next_ramp as f32 / 5.0).min(2.0),
        (my_sac_mana as f32 / 4.0).min(2.0),
        (me.lands_entered as f32 / 3.0).min(2.0),
        (me.life_gained.max(0) as f32 / 10.0).min(2.0),
        (delirium_card_types(game, &me.graveyard) as f32 / 4.0).min(2.0),
        (delirium_card_types(game, &them.graveyard) as f32 / 4.0).min(2.0),
        (best_gy_mv as f32 / 8.0).min(1.5),
        (gy_playable as f32 / 4.0).min(2.0),
        crew_active,
        crew_def,
        resolving_or_pending,
        clock_diff,
    ]);
}

/// 8 opponent archetype & interaction-threat features computed strictly from publicly visible opponent cards:
/// [sweeper, counterspell, face_burn, spot_removal, combat_trick_or_instant, avg_nonland_mv/5, creature_ratio, seen_frac]
pub fn opponent_archetype_features(game: &Game, seat: Seat) -> [f32; 8] {
    let opp = game.opponent(seat);
    let mut sweeper = 0.0f32;
    let mut counter = 0.0f32;
    let mut burn = 0.0f32;
    let mut removal = 0.0f32;
    let mut trick = 0.0f32;
    let mut mv_sum = 0.0f32;
    let mut creatures = 0.0f32;
    let mut nonlands = 0.0f32;
    let mut total_seen = 0.0f32;

    let mut inspect = |id: ObjId| {
        let o = game.obj(id);
        if o.owner != opp || o.token {
            return;
        }
        total_seen += 1.0;
        let def = &o.def;
        if def.types.contains(&CardType::Land) {
            return;
        }
        nonlands += 1.0;
        mv_sum += def.mana_value() as f32;
        if def.types.contains(&CardType::Creature) {
            creatures += 1.0;
        }
        let k = crate::policy::spell_kind(def);
        if k.sweeper {
            sweeper += 1.0;
        }
        if k.removal {
            removal += 1.0;
        }
        if k.face && k.damage.is_some() {
            burn += 1.0;
        }
        if k.pump || (def.types.contains(&CardType::Instant) && !k.removal && !k.face) {
            trick += 1.0;
        }
        if k.counter {
            counter += 1.0;
        }
    };

    for &id in game.battlefield.iter() {
        inspect(id);
    }
    for &id in game.player(opp).graveyard.iter() {
        inspect(id);
    }
    for st in game.stack.iter() {
        if st.controller == opp {
            inspect(st.card);
        }
    }
    for &id in game.exile.iter() {
        if !game.obj(id).exiled_face_down {
            inspect(id);
        }
    }
    let denom = nonlands.max(1.0);
    let opp_total = (total_seen + game.player(opp).hand.len() as f32 + game.player(opp).library.len() as f32).max(1.0);
    [
        (sweeper / 2.0).min(1.0),
        (counter / 3.0).min(1.0),
        (burn / 4.0).min(1.0),
        (removal / 4.0).min(1.0),
        (trick / 3.0).min(1.0),
        (mv_sum / denom / 5.0).min(2.0),
        creatures / denom,
        (total_seen / opp_total).min(1.0),
    ]
}

/// 12 binary ground-truth hidden-hand threat labels written to shards (`belief_meta.f16`) for training-time
/// auxiliary supervision ONLY (never passed as input to inference):
/// [has_counter, has_sweeper, has_spot_removal, has_burn_face, has_combat_trick, has_playable_instant_now,
///  has_creature, has_land, has_ramp_or_dork, has_gy_enabler_or_payoff, has_big_mana_bomb, has_artifact_enchantment_pw]
pub fn belief_meta(game: &Game, seat: Seat, _unseen_hand_count: usize) -> [f32; BELIEF_META_F] {
    let opp = game.opponent(seat);
    let opp_avail_mana = crate::policy::usable_mana_total(game, opp) as usize;
    belief_meta_with_lands(game, seat, opp_avail_mana)
}

/// Fast path for repeated threat scoring over resampled worlds sharing the same battlefield (`opp_avail_mana` includes
/// untapped lands, non-sick mana dorks, mana rocks, Lotus Field, and floating mana).
pub fn belief_meta_with_lands(game: &Game, seat: Seat, opp_avail_mana: usize) -> [f32; BELIEF_META_F] {
    let opp = game.opponent(seat);
    let mut out = [0.0f32; BELIEF_META_F];
    for &id in game.player(opp).hand.iter() {
        let def = &game.obj(id).def;
        if def.types.contains(&CardType::Land) {
            out[7] = 1.0;
            continue;
        }
        if def.types.contains(&CardType::Creature) {
            out[6] = 1.0;
        }
        if def.types.contains(&CardType::Artifact)
            || def.types.contains(&CardType::Enchantment)
            || def.types.contains(&CardType::Planeswalker)
        {
            out[11] = 1.0;
        }
        if def.mana_value() >= 5 {
            out[10] = 1.0;
        }
        if def.abilities.iter().any(|a| a.mana().is_some()) {
            out[8] = 1.0;
        }
        if def.subtypes.iter().any(|s| s == "Vehicle")
            || def.abilities.iter().any(|a| {
                a.from_graveyard()
                    || matches!(
                        a,
                        AbilityDef::FlashbackAbility { .. }
                            | AbilityDef::HarmonizeAbility { .. }
                            | AbilityDef::EscapeAbility { .. }
                            | AbilityDef::MayhemAbility { .. }
                    )
            })
        {
            out[9] = 1.0;
        }
        let is_instant = def.types.contains(&CardType::Instant) || def.abilities.contains(&AbilityDef::FlashAbility);
        if is_instant && (def.mana_value() as usize) <= opp_avail_mana {
            out[5] = 1.0;
        }
        let k = crate::policy::spell_kind(def);
        if k.sweeper {
            out[1] = 1.0;
        }
        if k.removal {
            out[2] = 1.0;
        }
        if k.face {
            out[3] = 1.0;
        }
        if k.pump {
            out[4] = 1.0;
        }
        if k.counter {
            out[0] = 1.0;
        }
    }
    out
}

/// The objects the seat sees (legacy helper kept for callers): stack, permanents, own hand, playable exile, top-K GY
pub fn visible(game: &Game, seat: Seat) -> Vec<ObjId> {
    let mut out: Vec<ObjId> = game.stack.iter().rev().map(|s| s.card).collect();
    out.extend(game.battlefield.iter().filter(|id| game.obj(**id).controller == seat));
    out.extend(game.battlefield.iter().filter(|id| game.obj(**id).controller != seat));
    out.extend(game.player(seat).hand.iter());
    out.extend(game.exile.iter().filter(|id| !game.obj(**id).exiled_face_down && game.may_play_now(**id, seat)));
    out.extend(game.player(seat).graveyard.iter().rev().take(GY_TOP_K));
    out.extend(game.player(game.opponent(seat)).graveyard.iter().rev().take(GY_TOP_K));
    out.dedup();
    out.truncate(MAX_ENT);
    out
}

/// What `seat` can't see that the critic may: the opponent's hand
pub fn hidden_entities(game: &Game, seat: Seat) -> (Vec<f32>, Vec<u32>) {
    hidden_entities_for(game, seat, BUCKETS as usize)
}

/// Opponent's hidden hand entities encoded with `buckets`-mode card IDs (`4096` or `32768`)
pub fn hidden_entities_for(game: &Game, seat: Seat, buckets: usize) -> (Vec<f32>, Vec<u32>) {
    let opp = game.opponent(seat);
    let mut f = Vec::new();
    let mut ids = Vec::new();
    for id in game.player(opp).hand.iter().take(MAX_ENT) {
        f.extend(entity(game, seat, *id, &[], true));
        ids.push(card_id_for_buckets(&game.obj(*id).def.name, buckets));
    }
    (f, ids)
}

fn named(a: &Answer) -> Option<ObjId> {
    match a {
        Answer::Obj(id) | Answer::Ability(id, _) => Some(*id),
        _ => None,
    }
}

#[inline]
fn action_header(seat: Seat, q: &Query, a: &Answer, quick: bool) -> [f32; ACT_F] {
    let mut f = [0f32; ACT_F];
    let kind = match a {
        Answer::Bool(false) => 0,
        Answer::Bool(true) => 1,
        Answer::Obj(_) => 2,
        Answer::Ability(..) => 3,
        Answer::Player(_) => 4,
        Answer::Int(_) => 5,
        Answer::Text(_) | Answer::ManaType(_) => 6,
        Answer::Mode(_) | Answer::ModeDone | Answer::ModeCancel => 7,
        Answer::Trigger(_) => 8,
        _ => 9,
    };
    f[kind] = 1.0;
    if let Answer::Player(p) = a {
        f[10] = (*p == seat) as u8 as f32;
        f[11] = (*p != seat) as u8 as f32;
    }
    f[12] = match a {
        Answer::Int(n) => *n as f32 / 5.0,
        Answer::Mode(n) | Answer::Trigger(n) => *n as f32 / 3.0,
        _ => 0.0,
    };
    if let Answer::Ability(_, i) = a {
        f[13] = *i as f32 / 3.0;
    }
    f[14] = quick as u8 as f32;
    // a creature answered to the blockers question is a blocker; to the attackers one, an attacker toggled
    f[15] = matches!(q, Query::Blockers { .. } | Query::Attackers { .. }) as u8 as f32;
    f
}

#[inline]
fn parse_wubrgc_choice(s: &str) -> Option<usize> {
    let t = s.trim().trim_start_matches('{').trim_end_matches('}').trim();
    if t.eq_ignore_ascii_case("w") || t.eq_ignore_ascii_case("white") {
        Some(0)
    } else if t.eq_ignore_ascii_case("u") || t.eq_ignore_ascii_case("blue") {
        Some(1)
    } else if t.eq_ignore_ascii_case("b") || t.eq_ignore_ascii_case("black") {
        Some(2)
    } else if t.eq_ignore_ascii_case("r") || t.eq_ignore_ascii_case("red") {
        Some(3)
    } else if t.eq_ignore_ascii_case("g") || t.eq_ignore_ascii_case("green") {
        Some(4)
    } else if t.eq_ignore_ascii_case("c") || t.eq_ignore_ascii_case("colorless") {
        Some(5)
    } else {
        None
    }
}

#[inline]
fn tactical_text_hint(text: &str) -> f32 {
    if text.is_empty() {
        return 0.0;
    }
    let low = text.to_ascii_lowercase();
    let pos = low.contains("destroy")
        || low.contains("exile")
        || low.contains("damage")
        || low.contains("counter")
        || low.contains("draw")
        || low.contains("gainlife")
        || ((low.contains("gain ") || low.contains("gains ")) && low.contains("life"));
    let neg = low.contains("sacrifice")
        || low.contains("discard")
        || low.contains("loselife")
        || ((low.contains("lose ") || low.contains("loses ") || low.contains("pay ")) && low.contains("life"));
    if pos && !neg {
        0.5
    } else if neg && !pos {
        -0.5
    } else {
        0.0
    }
}

#[inline]
fn active_stack_top(game: &Game) -> Option<&StackItem> {
    game.moding.as_ref().or(game.resolving_item.as_ref()).or_else(|| game.stack.last())
}

#[allow(clippy::too_many_arguments)]
fn encode_action_v5_tail(
    game: &Game,
    seat: Seat,
    q: &Query,
    a: &Answer,
    cand_idx: usize,
    buckets: usize,
    flags: &BoardLayerFlags,
    top_stack_tok: Option<u8>,
    find_tok: &dyn Fn(ObjId) -> Option<u8>,
    f: &mut [f32; ACT_F],
    id: &mut u32,
    act_ent_idx: &mut u8,
) {
    match a {
        Answer::ManaType(s) => {
            if let Some(ci) = parse_wubrgc_choice(s) {
                f[65 + ci] = 1.0;
            }
        }
        Answer::Text(s) => {
            if let Some(ci) = parse_wubrgc_choice(s) {
                f[65 + ci] = 1.0;
            } else {
                f[71] = 1.0;
            }
            f[76] = tactical_text_hint(s);
        }
        _ => {}
    }

    let top_item = active_stack_top(game);

    match q {
        Query::ChooseMode { .. } => {
            if let Answer::Mode(m) = a {
                f[72] = (*m as f32 / 4.0).clamp(0.0, 2.0);
                if let Some(top) = top_item {
                    let def = game.item_def(top);
                    let effects: &[EffectDef] = if let Some((ab_i, _)) = top.ability {
                        def.abilities
                            .get(ab_i)
                            .and_then(|ab| ab.trigger_modes().into_iter().nth(*m).map(|(ef, _)| ef))
                            .unwrap_or(&[])
                    } else {
                        def.spell.mode(*m).0
                    };
                    if !effects.is_empty() {
                        f[76] = tactical_text_hint(&format!("{effects:?}"));
                    }
                }
            }
            if let Some(top) = top_item {
                if *id == 0 {
                    *id = card_id_for_buckets(&game.item_def(top).name, buckets);
                }
                if *act_ent_idx == NO_ENT {
                    *act_ent_idx = top_stack_tok.or_else(|| find_tok(top.card)).unwrap_or(NO_ENT);
                }
            }
        }
        Query::ChooseAbility { source, .. } => {
            let idx_val = match a {
                Answer::Ability(_, ab_i) => *ab_i,
                _ => cand_idx,
            };
            f[72] = (idx_val as f32 / 4.0).clamp(0.0, 2.0);
            if (source.0 as usize) < game.objs.len() {
                let hidden = game.obj(*source).zone == Zone::Hand && game.obj(*source).owner != seat;
                if !hidden {
                    if *id == 0 {
                        *id = card_id_for_buckets(&game.obj(*source).def.name, buckets);
                    }
                    if *act_ent_idx == NO_ENT {
                        *act_ent_idx = find_tok(*source).unwrap_or(NO_ENT);
                    }
                    if let Answer::Ability(src, ab_i) = a {
                        let sdef = &game.obj(*src).def;
                        if let Some(adv) = sdef.adventure.as_ref() {
                            if *ab_i == 0 {
                                f[76] = tactical_text_hint(&format!("{:?}", adv.spell.effects));
                            } else if *ab_i == 1 {
                                f[76] = 0.5;
                            }
                        } else if let Some(ab) = sdef.abilities.get(*ab_i) {
                            let hint = ab
                                .activated()
                                .map(|(rule, ef, _, _, _)| {
                                    let h = tactical_text_hint(rule);
                                    if h != 0.0 { h } else { tactical_text_hint(&format!("{ef:?}")) }
                                })
                                .unwrap_or(0.0);
                            f[76] = hint;
                        }
                    }
                }
            }
        }
        Query::Choice { choices, .. } => {
            let pos = match a {
                Answer::Text(s) => choices.iter().position(|c| c == s).unwrap_or(cand_idx),
                _ => cand_idx,
            };
            f[72] = (pos as f32 / 4.0).clamp(0.0, 2.0);
            if let Some(top) = top_item {
                if *id == 0 {
                    *id = card_id_for_buckets(&game.item_def(top).name, buckets);
                }
                if *act_ent_idx == NO_ENT {
                    *act_ent_idx = top_stack_tok.or_else(|| find_tok(top.card)).unwrap_or(NO_ENT);
                }
            }
        }
        Query::PickTrigger { triggers, .. } => {
            f[73] = 1.0;
            if let Answer::Trigger(ti) = a {
                if let Some((src, rule)) = triggers.get(*ti) {
                    if (src.0 as usize) < game.objs.len() {
                        let hidden = game.obj(*src).zone == Zone::Hand && game.obj(*src).owner != seat;
                        if !hidden {
                            *id = card_id_for_buckets(&game.obj(*src).def.name, buckets);
                            *act_ent_idx = find_tok(*src).unwrap_or(NO_ENT);
                        }
                    }
                    f[76] = tactical_text_hint(rule);
                }
            }
        }
        Query::BlockTarget { .. } => {
            f[74] = 1.0;
        }
        Query::YesNo { message } => {
            if let Answer::Bool(b) = a {
                f[75] = if *b { 1.0 } else { -1.0 };
                if let Some((left, right)) = game.yes_no_buttons.as_ref() {
                    f[76] = tactical_text_hint(if *b { left } else { right });
                } else if *b {
                    f[76] = tactical_text_hint(message);
                }
            }
            if let Some(top) = top_item {
                if *id == 0 {
                    *id = card_id_for_buckets(&game.item_def(top).name, buckets);
                }
                if *act_ent_idx == NO_ENT {
                    *act_ent_idx = top_stack_tok.or_else(|| find_tok(top.card)).unwrap_or(NO_ENT);
                }
            } else if let Some(&bid) = game
                .battlefield
                .iter()
                .find(|&&bid| !game.obj(bid).def.name.is_empty() && message.contains(game.obj(bid).def.name.as_str()))
            {
                if *id == 0 {
                    *id = card_id_for_buckets(&game.obj(bid).def.name, buckets);
                }
                if *act_ent_idx == NO_ENT {
                    *act_ent_idx = find_tok(bid).unwrap_or(NO_ENT);
                }
            }
        }
        _ => {}
    }

    encode_action_v6_tail(game, seat, q, a, flags, top_item, f);
}

fn encode_action_v6_tail(
    game: &Game,
    seat: Seat,
    q: &Query,
    a: &Answer,
    flags: &BoardLayerFlags,
    top_item: Option<&StackItem>,
    f: &mut [f32; ACT_F],
) {
    if let Some(oid) = named(a) {
        if (oid.0 as usize) < game.objs.len() {
            let o = game.obj(oid);
            let hidden = o.zone == Zone::Hand && o.owner != seat;
            if !hidden {
                let prod = produced_mana_wubrgc(&o.def);
                f[77..83].copy_from_slice(&prod);
                if o.def.types.contains(&CardType::Land) {
                    let et = enters_tapped_hint_def(&o.def);
                    f[83] = if et >= 0.9 {
                        -1.0
                    } else if et > 0.0 {
                        -0.25
                    } else {
                        1.0
                    };
                }
                f[84] = (o.def.mana_value() as f32 / 6.0).min(2.5);
            }
        }
    }

    match q {
        Query::ChooseAbility { source, .. } => {
            if (source.0 as usize) < game.objs.len() {
                let o = game.obj(*source);
                let hidden = o.zone == Zone::Hand && o.owner != seat;
                if !hidden {
                    if let Answer::Ability(_, ab_i) = a {
                        if let Some(adv) = o.def.adventure.as_ref() {
                            if *ab_i == 0 {
                                f[84] = (adv.mana_value() as f32 / 6.0).min(2.5);
                                f[85] = if adv.omen { -1.0 } else { -0.5 };
                            } else if *ab_i == 1 {
                                f[84] = (o.def.mana_value() as f32 / 6.0).min(2.5);
                                f[85] = 1.0;
                            }
                        } else if let Some(ab) = o.def.abilities.get(*ab_i) {
                            if let Some((_, _, _, costs, _)) = ab.activated() {
                                let mut mv = 0u32;
                                for c in costs {
                                    if let CostDef::ManaCost { cost } = c {
                                        if let Ok(mc) = ManaCost::parse(cost) {
                                            mv += mc.mana_value();
                                        }
                                    }
                                }
                                f[84] = (mv as f32 / 6.0).min(2.5);
                            }
                        }
                    }
                }
            }
        }
        Query::Cards { .. } => {
            if let Some(crew) = game.crewing.as_ref() {
                let need = crew.need.max(1);
                let rem = (crew.need - crew.selected_power).max(0);
                match a {
                    Answer::Obj(oid) if (oid.0 as usize) < game.objs.len() => {
                        let o = game.obj(*oid);
                        let (p, t) = flags.creature_pt(game, *oid, o);
                        let cp = if !crew.saddle && game.has_ability(*oid, &AbilityDef::CrewSaddleWithToughnessAbility) {
                            t
                        } else {
                            p
                        };
                        f[86] = (cp.max(0) as f32 / need as f32).min(2.0);
                        let sick = o.sick && !flags.has_keyword(game, *oid, o, 6, &AbilityDef::HasteAbility);
                        f[87] = if rem > 0 && (sick || cp >= rem) { 1.0 } else { -0.5 };
                    }
                    Answer::Bool(false) => {
                        f[86] = if crew.selected_power >= crew.need { 1.0 } else { -1.0 };
                        f[87] = if crew.selected_power >= crew.need { 1.0 } else { -1.0 };
                    }
                    _ => {}
                }
            }
        }
        Query::Target { .. } => {
            if let (Answer::Obj(tid), Some(top)) = (a, top_item) {
                if (tid.0 as usize) < game.objs.len() {
                    let to = game.obj(*tid);
                    if to.zone == Zone::Battlefield && to.is(CardType::Creature) {
                        let (_, tt) = flags.creature_pt(game, *tid, to);
                        let rem_t = (tt - to.damage).max(0);
                        let sk = crate::policy::spell_kind(game.item_def(top));
                        let indest = flags.has_keyword(game, *tid, to, 12, &AbilityDef::IndestructibleAbility);
                        let kills = (sk.removal && !indest)
                            || sk.damage.is_some_and(|dmg| !indest && dmg >= rem_t);
                        if kills {
                            f[88] = if to.controller != seat { 1.0 } else { -1.0 };
                        }
                    }
                }
            }
        }
        Query::BlockTarget { .. } => {
            if let Answer::Obj(atk_id) = a {
                if (atk_id.0 as usize) < game.objs.len() {
                    let ao = game.obj(*atk_id);
                    if ao.zone == Zone::Battlefield && ao.is(CardType::Creature) {
                        let (ap, _) = flags.creature_pt(game, *atk_id, ao);
                        f[90] = (ap.max(0) as f32 / game.player(seat).life.max(1) as f32).min(2.0);
                    }
                }
            }
        }
        Query::Blockers { .. } => {
            if let Answer::Obj(blk_id) = a {
                if (blk_id.0 as usize) < game.objs.len() {
                    let bo = game.obj(*blk_id);
                    if bo.zone == Zone::Battlefield && bo.is(CardType::Creature) {
                        let (bp, bt) = flags.creature_pt(game, *blk_id, bo);
                        let b_dt = flags.has_keyword(game, *blk_id, bo, 1, &AbilityDef::DeathtouchAbility);
                        let b_ind = flags.has_keyword(game, *blk_id, bo, 12, &AbilityDef::IndestructibleAbility);
                        let mut can_kill = false;
                        let mut can_survive = false;
                        let mut best_saved = 0i32;
                        for &aid in game.battlefield.iter() {
                            let ao = game.obj(aid);
                            if ao.controller == seat || ao.attacking.is_none() || !ao.is(CardType::Creature) {
                                continue;
                            }
                            if flags.has_keyword(game, aid, ao, 0, &AbilityDef::FlyingAbility)
                                && !flags.has_keyword(game, *blk_id, bo, 0, &AbilityDef::FlyingAbility)
                                && !flags.has_keyword(game, *blk_id, bo, 7, &AbilityDef::ReachAbility)
                            {
                                continue;
                            }
                            let (ap, at) = flags.creature_pt(game, aid, ao);
                            let a_dt = flags.has_keyword(game, aid, ao, 1, &AbilityDef::DeathtouchAbility);
                            let a_ind = flags.has_keyword(game, aid, ao, 12, &AbilityDef::IndestructibleAbility);
                            if !a_ind && ((b_dt && bp > 0) || bp >= at - ao.damage) {
                                can_kill = true;
                            }
                            if b_ind || (!a_dt && bt - bo.damage > ap) {
                                can_survive = true;
                            }
                            best_saved = best_saved.max(ap.max(0));
                        }
                        f[88] = can_kill as u8 as f32;
                        f[89] = can_survive as u8 as f32;
                        f[90] = (best_saved as f32 / game.player(seat).life.max(1) as f32).min(2.0);
                    }
                }
            }
        }
        Query::YesNo { message } => {
            if let Answer::Bool(b) = a {
                let (tl, fl) = crate::policy::yes_no_lethal_sides(game, seat, message);
                let this_lethal = if *b { tl } else { fl };
                if this_lethal {
                    f[91] = -1.0;
                } else if let Some((left, right)) = game.yes_no_buttons.as_ref() {
                    let txt = if *b { left } else { right };
                    f[91] = if txt.to_ascii_lowercase().contains("life") { -0.25 } else { 0.5 };
                }
            }
        }
        Query::Amount { min, .. } => {
            if let Answer::Int(x) = a {
                let avail = flags.avail_mana[seat.min(1)].max(1) as f32;
                f[84] = (*x as f32 / 10.0).clamp(0.0, 2.5);
                f[92] = (((*x - *min).max(0)) as f32 / avail).clamp(0.0, 2.0);
            }
        }
        _ => {}
    }
}

/// One candidate's features (`quick`: it's the quick answers' pick)
pub fn action(game: &Game, seat: Seat, q: &Query, a: &Answer, quick: bool, playable: &[ObjId]) -> ([f32; ACT_F], u32) {
    let flags = BoardLayerFlags::scan(game);
    let mut ae = NO_ENT;
    action_with_flags(game, seat, q, a, 0, quick, playable, &flags, BUCKETS as usize, None, &|_| None, &mut ae)
}

#[allow(clippy::too_many_arguments)]
fn action_with_flags(
    game: &Game,
    seat: Seat,
    q: &Query,
    a: &Answer,
    cand_idx: usize,
    quick: bool,
    playable: &[ObjId],
    flags: &BoardLayerFlags,
    buckets: usize,
    top_stack_tok: Option<u8>,
    find_tok: &dyn Fn(ObjId) -> Option<u8>,
    act_ent_idx: &mut u8,
) -> ([f32; ACT_F], u32) {
    let mut f = action_header(seat, q, a, quick);
    let mut id = 0;
    if let Some(o) = named(a) {
        if let Some(ei) = find_tok(o) {
            *act_ent_idx = ei;
        }
        if (o.0 as usize) < game.objs.len() {
            let hidden = game.obj(o).zone == Zone::Hand && game.obj(o).owner != seat;
            if !hidden {
                let ent_f = entity_with_flags(game, seat, o, playable, false, flags, 1);
                f[16..16 + ENT_F_V4].copy_from_slice(&ent_f[..ENT_F_V4]);
                id = card_id_for_buckets(&game.obj(o).def.name, buckets);
            }
        }
    }
    encode_action_v5_tail(
        game,
        seat,
        q,
        a,
        cand_idx,
        buckets,
        flags,
        top_stack_tok,
        find_tok,
        &mut f,
        &mut id,
        act_ent_idx,
    );
    (f, id)
}

#[derive(Clone)]
enum EntEntry {
    VirtualStack(bool, usize), // (true = game.moding, false = game.resolving_item; pos_from_top)
    Stack(usize, usize),       // (index into game.stack, pos_from_top where 0 = top)
    Obj(ObjId),
    Group(ObjId, Vec<ObjId>),
}

/// Builds the `Obs-v6` prioritized & grouped entity list (capped at `MAX_ENT = 96`):
/// `VirtualStack (moding/resolving_item) -> Stack (top-first LIFO) -> Own Hand -> Playable Exile -> Non-land Battlefield (own & opp) -> Grouped Basic Lands / Identical Clean Tokens (+ ungrouped lands, own & opp) -> Smart-Priority Grouped Top-16 Graveyards (own & opp) -> Other Face-Up Exile`.
fn build_ent_entries(game: &Game, seat: Seat) -> Vec<EntEntry> {
    let opp = game.opponent(seat);
    let mut entries: Vec<EntEntry> = Vec::with_capacity(MAX_ENT);

    // 1. Virtual resolving / moding spell at top of stack, followed by stack items (top-to-bottom LIFO)
    let mut stack_pos = 0usize;
    if game.moding.is_some() {
        entries.push(EntEntry::VirtualStack(true, stack_pos));
        stack_pos += 1;
    }
    if game.resolving_item.is_some() && entries.len() < MAX_ENT {
        entries.push(EntEntry::VirtualStack(false, stack_pos));
        stack_pos += 1;
    }
    for si in (0..game.stack.len()).rev() {
        if entries.len() >= MAX_ENT {
            return entries;
        }
        entries.push(EntEntry::Stack(si, stack_pos));
        stack_pos += 1;
    }

    // 2. Own hand (never dropped on Go-Wide boards)
    for &id in &game.player(seat).hand {
        if entries.len() >= MAX_ENT {
            return entries;
        }
        entries.push(EntEntry::Obj(id));
    }

    // 3. Playable face-up exile (Impulse draw, Foretell, Plot, Adventure, Escape-like exile)
    let mut playable_exile: Vec<ObjId> = Vec::new();
    for &id in game.exile.iter() {
        let obj = game.obj(id);
        if !obj.exiled_face_down && game.may_play_now(id, seat) {
            if entries.len() >= MAX_ENT {
                return entries;
            }
            playable_exile.push(id);
            entries.push(EntEntry::Obj(id));
        }
    }

    // O(1) bitset pre-scan of attachments & stack targets so targeted/equipped/enchanted permanents stay ungrouped
    let mut dirty_bits = [0u64; 8];
    let mut dirty_extra: Vec<ObjId> = Vec::new();
    let mut mark_dirty = |oid: ObjId| {
        let u = oid.0 as usize;
        if u < 512 {
            dirty_bits[u >> 6] |= 1u64 << (u & 63);
        } else if !dirty_extra.contains(&oid) {
            dirty_extra.push(oid);
        }
    };
    for &id in game.battlefield.iter() {
        if let Some((att, _)) = game.obj(id).attached_to {
            mark_dirty(att);
        }
    }
    for s in game
        .stack
        .iter()
        .chain(game.moding.iter())
        .chain(game.resolving_item.iter())
    {
        for t in s.targets.iter().flatten() {
            if let Target::Obj(tid) = *t {
                mark_dirty(tid);
            }
        }
    }
    let is_dirty_target = |oid: ObjId| -> bool {
        let u = oid.0 as usize;
        if u < 512 {
            (dirty_bits[u >> 6] & (1u64 << (u & 63))) != 0
        } else {
            dirty_extra.contains(&oid)
        }
    };

    let is_clean = |id: ObjId, o: &playmat_engine::state::Obj| -> bool {
        o.counters.is_empty()
            && o.attached_to.is_none()
            && !is_dirty_target(id)
            && o.attacking.is_none()
            && o.blocking.is_empty()
            && !o.blocked
            && o.damage == 0
    };
    let is_groupable_token = |id: ObjId, o: &playmat_engine::state::Obj| -> bool {
        o.token
            && !o.is(CardType::Land)
            && is_clean(id, o)
            && !o.def.subtypes.iter().any(|s| s == "Aura" || s == "Equipment")
    };
    let is_groupable_basic_land = |id: ObjId, o: &playmat_engine::state::Obj| -> bool {
        o.is(CardType::Land)
            && !o.is(CardType::Creature)
            && is_clean(id, o)
            && (o.def.supertypes.iter().any(|s| s.eq_ignore_ascii_case("basic"))
                || matches!(o.def.name.as_str(), "Plains" | "Island" | "Swamp" | "Mountain" | "Forest" | "Wastes"))
    };

    // 4. Non-land ungrouped battlefield permanents (own then opponent)
    for ctrl in [seat, opp] {
        for &id in game.battlefield.iter() {
            if entries.len() >= MAX_ENT {
                return entries;
            }
            let o = game.obj(id);
            if o.controller == ctrl && !o.is(CardType::Land) && !is_groupable_token(id, o) {
                entries.push(EntEntry::Obj(id));
            }
        }
    }

    // 5. Grouped identical vanilla tokens, non-basic/modified lands, and grouped basic lands (own then opponent)
    for ctrl in [seat, opp] {
        let mut tok_groups: Vec<(&str, bool, bool, Vec<ObjId>)> = Vec::new();
        let mut ungrouped_lands: Vec<ObjId> = Vec::new();
        let mut land_groups: Vec<(&str, bool, bool, Vec<ObjId>)> = Vec::new();

        for &id in game.battlefield.iter() {
            let o = game.obj(id);
            if o.controller != ctrl {
                continue;
            }
            if is_groupable_token(id, o) {
                let key = (o.def.name.as_str(), o.tapped, o.sick);
                if let Some(g) = tok_groups.iter_mut().find(|g| (g.0, g.1, g.2) == key) {
                    g.3.push(id);
                } else {
                    tok_groups.push((key.0, key.1, key.2, vec![id]));
                }
            } else if o.is(CardType::Land) {
                if is_groupable_basic_land(id, o) {
                    let key = (o.def.name.as_str(), o.tapped, o.sick);
                    if let Some(g) = land_groups.iter_mut().find(|g| (g.0, g.1, g.2) == key) {
                        g.3.push(id);
                    } else {
                        land_groups.push((key.0, key.1, key.2, vec![id]));
                    }
                } else {
                    ungrouped_lands.push(id);
                }
            }
        }

        for (_, _, _, members) in tok_groups {
            if entries.len() >= MAX_ENT {
                return entries;
            }
            if members.len() > 1 {
                entries.push(EntEntry::Group(members[0], members));
            } else {
                entries.push(EntEntry::Obj(members[0]));
            }
        }
        for id in ungrouped_lands {
            if entries.len() >= MAX_ENT {
                return entries;
            }
            entries.push(EntEntry::Obj(id));
        }
        for (_, _, _, members) in land_groups {
            if entries.len() >= MAX_ENT {
                return entries;
            }
            if members.len() > 1 {
                entries.push(EntEntry::Group(members[0], members));
            } else {
                entries.push(EntEntry::Obj(members[0]));
            }
        }
    }

    // 6. Smart-priority grouped Top-16 graveyards (own then opponent; public zone, zero leak):
    //    Prioritizes GY-castable/activatable cards, Vehicles (Parhelion II), high-MV reanimator targets, and Artifacts,
    //    while grouping identical clean duplicate copies in GY so self-mill never evicts key targets.
    let gy_land_ok = has_gy_land_permission(game, seat);
    for ctrl in [seat, opp] {
        let gy = &game.player(ctrl).graveyard;
        let mut gy_groups: Vec<(&str, u8, u32, usize, Vec<ObjId>)> = Vec::new();
        for (pos, &id) in gy.iter().enumerate() {
            let o = game.obj(id);
            let d = &o.def;
            let gy_cast = game.may_play_now(id, ctrl)
                || d.abilities.iter().any(|ab| {
                    ab.from_graveyard()
                        || matches!(
                            ab,
                            AbilityDef::FlashbackAbility { .. }
                                | AbilityDef::HarmonizeAbility { .. }
                                | AbilityDef::EscapeAbility { .. }
                                | AbilityDef::MayhemAbility { .. }
                        )
                });
            let is_veh = d.subtypes.iter().any(|s| s == "Vehicle");
            let is_cr = d.types.contains(&CardType::Creature);
            let is_art = d.types.contains(&CardType::Artifact);
            let is_ld = d.types.contains(&CardType::Land);
            let tier: u8 = if gy_cast || (ctrl == seat && gy_land_ok && is_ld) {
                3
            } else if is_veh || (is_cr && d.mana_value() >= 4) {
                2
            } else if is_cr || is_art {
                1
            } else {
                0
            };
            let clean_gy = o.counters.is_empty() && !o.play_free && o.play_cost.is_none() && !is_dirty_target(id);
            if clean_gy {
                if let Some(g) = gy_groups.iter_mut().find(|g| !g.0.is_empty() && g.0 == d.name.as_str()) {
                    g.1 = g.1.max(tier);
                    g.3 = pos;
                    g.4.push(id);
                    continue;
                }
                gy_groups.push((d.name.as_str(), tier, d.mana_value(), pos, vec![id]));
            } else {
                gy_groups.push(("", tier, d.mana_value(), pos, vec![id]));
            }
        }
        gy_groups.sort_by_key(|a| std::cmp::Reverse((a.1, a.2, a.3)));
        for (_, _, _, _, mut members) in gy_groups.into_iter().take(GY_TOP_K) {
            if entries.len() >= MAX_ENT {
                return entries;
            }
            members.reverse();
            if members.len() > 1 {
                entries.push(EntEntry::Group(members[0], members));
            } else {
                entries.push(EntEntry::Obj(members[0]));
            }
        }
    }

    // 7. Other face-up exile (never includes face-down hidden exiled cards)
    for &id in game.exile.iter() {
        if entries.len() >= MAX_ENT {
            return entries;
        }
        if !game.obj(id).exiled_face_down && !playable_exile.contains(&id) {
            entries.push(EntEntry::Obj(id));
        }
    }
    entries
}

/// The seat's observation at question `q`, with its candidate answers (`candidates[0]` the quick one),
/// using legacy `BUCKETS = 4096` card IDs.
pub fn observe(game: &Game, seat: Seat, q: &Query, candidates: &[Answer]) -> Obs {
    observe_for(game, seat, q, candidates, BUCKETS as usize)
}

/// The seat's observation at question `q` encoded for a `buckets`-row card table (`4096` or `32768`).
pub fn observe_for(game: &Game, seat: Seat, q: &Query, candidates: &[Answer], buckets: usize) -> Obs {
    let playable: &[ObjId] = match q {
        Query::Priority { playable } => playable,
        _ => &[],
    };
    let flags = BoardLayerFlags::scan(game);
    let entries = build_ent_entries(game, seat);
    let n_ent = entries.len();
    let mut o = Obs {
        glob: global_with_flags(game, seat, q, &flags),
        ents: Vec::with_capacity(n_ent * ENT_F),
        ent_ids: Vec::with_capacity(n_ent),
        ent_rel_idx: vec![NO_ENT; n_ent * REL_K],
        ent_rel_type: vec![0; n_ent * REL_K],
        acts: Vec::with_capacity(candidates.len() * ACT_F),
        act_ids: Vec::with_capacity(candidates.len()),
        act_ent_idx: vec![NO_ENT; candidates.len()],
    };

    // O(1) stack-allocated ObjId -> entity token index lookup tables (`[u8; 512]` + rare overflow fallback)
    let mut stack_lut = [NO_ENT; 512];
    let mut obj_lut = [NO_ENT; 512];
    let mut stack_extra: Vec<(ObjId, u8)> = Vec::new();
    let mut obj_extra: Vec<(ObjId, u8)> = Vec::new();
    let mut set_stack_tok = |oid: ObjId, tok: u8| {
        let u = oid.0 as usize;
        if u < 512 {
            if stack_lut[u] == NO_ENT {
                stack_lut[u] = tok;
            }
        } else if !stack_extra.iter().any(|(k, _)| *k == oid) {
            stack_extra.push((oid, tok));
        }
    };
    let mut set_obj_tok = |oid: ObjId, tok: u8| {
        let u = oid.0 as usize;
        if u < 512 {
            if obj_lut[u] == NO_ENT {
                obj_lut[u] = tok;
            }
        } else if !obj_extra.iter().any(|(k, _)| *k == oid) {
            obj_extra.push((oid, tok));
        }
    };

    let mut top_stack_tok: Option<u8> = None;
    for (idx, entry) in entries.iter().enumerate() {
        match entry {
            EntEntry::VirtualStack(is_moding, pos) => {
                let s = if *is_moding {
                    game.moding.as_ref().unwrap()
                } else {
                    game.resolving_item.as_ref().unwrap()
                };
                let (feat, cid) = stack_entity(game, seat, s, *pos, buckets);
                o.ents.extend(feat);
                o.ent_ids.push(cid);
                if *pos == 0 {
                    top_stack_tok = Some(idx as u8);
                }
                if s.ability.is_none() {
                    set_stack_tok(s.card, idx as u8);
                }
            }
            EntEntry::Stack(si, pos) => {
                let s = &game.stack[*si];
                let (feat, cid) = stack_entity(game, seat, s, *pos, buckets);
                o.ents.extend(feat);
                o.ent_ids.push(cid);
                if *pos == 0 {
                    top_stack_tok = Some(idx as u8);
                }
                if s.ability.is_none() {
                    set_stack_tok(s.card, idx as u8);
                }
            }
            EntEntry::Obj(id) => {
                o.ents.extend(entity_with_flags(game, seat, *id, playable, false, &flags, 1));
                o.ent_ids.push(card_id_for_buckets(&game.obj(*id).def.name, buckets));
                set_obj_tok(*id, idx as u8);
            }
            EntEntry::Group(rep, members) => {
                let mut feat = entity_with_flags(game, seat, *rep, playable, false, &flags, members.len());
                if feat[47] == 0.0 && members.iter().any(|m| playable.contains(m)) {
                    feat[47] = 1.0;
                }
                o.ents.extend(feat);
                o.ent_ids.push(card_id_for_buckets(&game.obj(*rep).def.name, buckets));
                for &mid in members {
                    set_obj_tok(mid, idx as u8);
                }
            }
        }
    }
    let get_obj_tok = |oid: ObjId| -> Option<u8> {
        let u = oid.0 as usize;
        let v = if u < 512 {
            obj_lut[u]
        } else {
            obj_extra.iter().find(|(k, _)| *k == oid).map_or(NO_ENT, |(_, v)| *v)
        };
        (v != NO_ENT).then_some(v)
    };
    let get_stack_tok = |oid: ObjId| -> Option<u8> {
        let u = oid.0 as usize;
        let v = if u < 512 {
            stack_lut[u]
        } else {
            stack_extra.iter().find(|(k, _)| *k == oid).map_or(NO_ENT, |(_, v)| *v)
        };
        (v != NO_ENT).then_some(v)
    };
    let find_tok = |oid: ObjId| -> Option<u8> {
        if (oid.0 as usize) < game.objs.len() && game.obj(oid).zone == Zone::Stack {
            get_stack_tok(oid).or_else(|| get_obj_tok(oid))
        } else {
            get_obj_tok(oid).or_else(|| get_stack_tok(oid))
        }
    };

    let mut push_edge = |idx: usize, ti: u8, etype: u8| {
        if ti == NO_ENT || ti as usize == idx || etype == 0 {
            return;
        }
        let base = idx * REL_K;
        for k in 0..REL_K {
            if o.ent_rel_idx[base + k] == ti {
                return;
            }
            if o.ent_rel_idx[base + k] == NO_ENT {
                o.ent_rel_idx[base + k] = ti;
                o.ent_rel_type[base + k] = etype;
                return;
            }
        }
    };

    // Populate up to `REL_K = 3` sparse relational edges per entity:
    //   1: stack_item -> targeted entity (multi-target spells/abilities populate up to 3 distinct targets)
    //   2: blocker -> attacker (multi-blocking creatures populate up to 3 attackers)
    //   3: aura/equipment/banishing-exile -> attached/exiling permanent
    //   4: stack ability -> source permanent on battlefield
    for (idx, entry) in entries.iter().enumerate() {
        match entry {
            EntEntry::VirtualStack(is_moding, _) => {
                let s = if *is_moding {
                    game.moding.as_ref().unwrap()
                } else {
                    game.resolving_item.as_ref().unwrap()
                };
                for t in s.targets.iter().flatten() {
                    if let Target::Obj(tid) = *t {
                        if let Some(ti) = find_tok(tid) {
                            push_edge(idx, ti, 1);
                        }
                    }
                }
                if let Some(src_i) = get_obj_tok(s.card) {
                    push_edge(idx, src_i, 4);
                }
            }
            EntEntry::Stack(si, _) => {
                let s = &game.stack[*si];
                for t in s.targets.iter().flatten() {
                    if let Target::Obj(tid) = *t {
                        if let Some(ti) = find_tok(tid) {
                            push_edge(idx, ti, 1);
                        }
                    }
                }
                if let Some(src_i) = get_obj_tok(s.card) {
                    push_edge(idx, src_i, 4);
                }
            }
            EntEntry::Obj(id) | EntEntry::Group(id, _) => {
                let obj = game.obj(*id);
                if obj.zone == Zone::Battlefield {
                    for &atk in &obj.blocking {
                        if let Some(ai) = get_obj_tok(atk) {
                            push_edge(idx, ai, 2);
                        }
                    }
                    if let Some((att, _)) = obj.attached_to {
                        if let Some(ai) = get_obj_tok(att) {
                            push_edge(idx, ai, 3);
                        }
                    }
                } else if obj.zone == Zone::Exile {
                    if let Some((ex_src, _)) = obj.exiled_with {
                        if let Some(ai) = get_obj_tok(ex_src) {
                            push_edge(idx, ai, 3);
                        }
                    }
                }
            }
        }
    }

    // Candidate actions + direct contextual entity pointer (`act_ent_idx`) + Obs-v5/v6 tail `[65..93]`.
    for (i, a) in candidates.iter().enumerate() {
        if let Some(oid) = named(a) {
            if let Some(ei) = find_tok(oid) {
                o.act_ent_idx[i] = ei;
            }
            if (oid.0 as usize) < game.objs.len() {
                let hidden = game.obj(oid).zone == Zone::Hand && game.obj(oid).owner != seat;
                if !hidden {
                    if let Some(ei) = get_obj_tok(oid).map(|v| v as usize) {
                        let mut f = action_header(seat, q, a, i == 0);
                        f[16..16 + ENT_F_V4].copy_from_slice(&o.ents[ei * ENT_F..ei * ENT_F + ENT_F_V4]);
                        f[16 + 47] = playable.contains(&oid) as u8 as f32;
                        let mut id = o.ent_ids[ei];
                        encode_action_v5_tail(
                            game,
                            seat,
                            q,
                            a,
                            i,
                            buckets,
                            &flags,
                            top_stack_tok,
                            &find_tok,
                            &mut f,
                            &mut id,
                            &mut o.act_ent_idx[i],
                        );
                        o.acts.extend(f);
                        o.act_ids.push(id);
                        continue;
                    }
                }
            }
        }
        let (f, id) = action_with_flags(
            game,
            seat,
            q,
            a,
            i,
            i == 0,
            playable,
            &flags,
            buckets,
            top_stack_tok,
            &find_tok,
            &mut o.act_ent_idx[i],
        );
        o.acts.extend(f);
        o.act_ids.push(id);
    }
    o
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::duel::{new_duel, Deck};
    use crate::search::{candidates, Table};
    use playmat_engine::decide::Decider;
    use playmat_engine::rules;
    use playmat_engine::state::{Boost, Grant};

    fn ref_entity(game: &Game, seat: Seat, id: ObjId, playable: &[ObjId], hidden: bool) -> [f32; ENT_F] {
        let mut f = [0f32; ENT_F];
        let o = game.obj(id);
        let on_field = o.zone == Zone::Battlefield;
        f[0] = (o.controller == seat) as u8 as f32;
        match o.zone {
            Zone::Hand => f[1] = 1.0,
            Zone::Battlefield => f[2] = 1.0,
            Zone::Stack => f[3] = 1.0,
            Zone::Graveyard => f[4] = 1.0,
            _ => f[5] = 1.0,
        }
        f[6] = hidden as u8 as f32;
        let def = &o.def;
        let has_t = |t: CardType| if on_field { game.has_type(id, t) } else { def.types.contains(&t) };
        for (i, t) in [
            CardType::Artifact,
            CardType::Creature,
            CardType::Enchantment,
            CardType::Instant,
            CardType::Land,
            CardType::Planeswalker,
            CardType::Sorcery,
            CardType::Battle,
        ]
        .into_iter()
        .enumerate()
        {
            f[7 + i] = has_t(t) as u8 as f32;
        }
        f[15] = o.token as u8 as f32;
        f[16] = def.mana_value() as f32 / 5.0;
        let is_veh = def.subtypes.iter().any(|s| s == "Vehicle");
        let (p, t) = if on_field && (has_t(CardType::Creature) || is_veh) {
            game.power_toughness(id)
        } else {
            (def.power, def.toughness)
        };
        f[17] = p as f32 / 5.0;
        f[18] = t as f32 / 5.0;
        f[19] = o.damage as f32 / 5.0;
        f[20] = o.tapped as u8 as f32;
        f[21] = (on_field && o.sick) as u8 as f32;
        f[22] = o.attacking.is_some() as u8 as f32;
        f[23] = !o.blocking.is_empty() as u8 as f32;
        f[24] = o.blocked as u8 as f32;
        let mut p1p1_total = 0i32;
        for (name, n) in &o.counters {
            match name.as_str() {
                "+1/+1" => p1p1_total += *n,
                "loyalty" => f[26] += *n as f32 / 5.0,
                _ => f[27] += *n as f32 / 3.0,
            }
        }
        if p1p1_total > 0 {
            f[25] = ((1.0 + p1p1_total as f32).sln() / 4.0f32.sln()).min(4.0);
        }
        let mut mark_color = |c: Color| {
            let i = match c {
                Color::W => 0,
                Color::U => 1,
                Color::B => 2,
                Color::R => 3,
                Color::G => 4,
            };
            f[28 + i] = 1.0;
        };
        if on_field {
            for c in game.colors(id) {
                mark_color(c);
            }
        } else {
            for &c in &def.colors {
                mark_color(c);
            }
        }
        for (i, k) in KEYWORDS.iter().enumerate() {
            f[33 + i] = if on_field { game.has_ability(id, k) } else { def.abilities.contains(k) } as u8 as f32;
        }
        f[46] = def.abilities.contains(&AbilityDef::FlashAbility) as u8 as f32;
        f[47] = playable.contains(&id) as u8 as f32;
        f[48] = def.subtypes.iter().any(|s| s == "Aura" || s == "Equipment") as u8 as f32;
        let flags = BoardLayerFlags::scan(game);
        encode_mana_cost_tail(def, &mut f);
        f[61] = 0.25;
        f[62] = (on_field && o.entered_turn == game.turn) as u8 as f32;
        f[63] = can_activate_permanent_now(game, seat, id, o, playable, &flags) as u8 as f32;
        f[64] = extra_evasion_protection_obj(game, id, o);
        encode_entity_v6_tail_def(def, Some(o), &mut f);
        if on_field {
            let saga_max = def
                .abilities
                .iter()
                .find_map(|ab| match ab {
                    AbilityDef::SagaAbility { max, .. } => Some(*max),
                    _ => None,
                })
                .unwrap_or(0);
            if saga_max > 0 {
                f[74] = (o.counter("lore").max(0) as f32 / saga_max.max(1) as f32).min(2.0);
            } else {
                let prog = o.counter("time").max(0) + o.counter("level").max(0) + o.counter("quest").max(0);
                if prog > 0 {
                    f[74] = (prog as f32 / 4.0).min(2.0);
                }
            }
            if f[12] != 0.0 && o.loyalty_used == 0 {
                let loy = o.counter("loyalty");
                let ult_ready = def.abilities.iter().any(|ab| {
                    matches!(ab, AbilityDef::LoyaltyAbility { .. })
                        && ab.activated().is_some_and(|(_, _, _, costs, _)| {
                            costs.iter().any(|c| matches!(c, CostDef::PayLoyaltyCost { amount } if *amount <= -3 && loy + *amount >= 0))
                        })
                });
                f[75] = if ult_ready { 1.0 } else { 0.5 };
            }
            f[79] = (o.chosen_type.is_some() || o.chosen_name.is_some()) as u8 as f32;
            if o.attacking.is_some() && f[8] != 0.0 {
                let atk_p = p.max(0);
                let proj = if !o.blocked {
                    atk_p
                } else if f[35] != 0.0 {
                    let deathtouch = f[34] != 0.0;
                    let mut absorb = 0i32;
                    for &bid in game.battlefield.iter() {
                        let bo = game.obj(bid);
                        if bo.blocking.contains(&id) {
                            if deathtouch {
                                absorb += 1;
                            } else {
                                let bt = game.power_toughness(bid).1 - bo.damage;
                                absorb += bt.max(1);
                            }
                        }
                    }
                    (atk_p - absorb).max(0)
                } else {
                    0
                };
                f[80] = (proj as f32 / 10.0).clamp(0.0, 2.0);
            }
        }
        f
    }

    #[allow(clippy::too_many_arguments)]
    fn ref_action(
        game: &Game,
        seat: Seat,
        q: &Query,
        a: &Answer,
        cand_idx: usize,
        quick: bool,
        playable: &[ObjId],
        top_stack_tok: Option<u8>,
        find_tok: &dyn Fn(ObjId) -> Option<u8>,
    ) -> ([f32; ACT_F], u32, u8) {
        let flags = BoardLayerFlags::scan(game);
        let mut f = action_header(seat, q, a, quick);
        let mut id = 0;
        let mut ae = NO_ENT;
        if let Some(o) = named(a) {
            if let Some(ei) = find_tok(o) {
                ae = ei;
            }
            if (o.0 as usize) < game.objs.len() {
                let hidden = game.obj(o).zone == Zone::Hand && game.obj(o).owner != seat;
                let rf = ref_entity(game, seat, o, playable, false);
                f[16..16 + ENT_F_V4].copy_from_slice(&rf[..ENT_F_V4]);
                if !hidden {
                    id = card_id(&game.obj(o).def.name);
                } else {
                    f[16..16 + ENT_F_V4].fill(0.0);
                }
            }
        }
        encode_action_v5_tail(
            game,
            seat,
            q,
            a,
            cand_idx,
            BUCKETS as usize,
            &flags,
            top_stack_tok,
            find_tok,
            &mut f,
            &mut id,
            &mut ae,
        );
        (f, id, ae)
    }

    fn ref_global(game: &Game, seat: Seat, q: &Query) -> Vec<f32> {
        let mut g: Vec<f32> = fitted::features(game, seat).iter().map(|v| *v as f32).collect();
        let opp = game.opponent(seat);
        g[16] = game.player(seat).hand.iter().map(|id| game.obj(*id).def.mana_value() as f32).sum::<f32>() / 10.0;
        let lands = |s: Seat, untapped: bool| {
            game.battlefield
                .iter()
                .filter(|id| {
                    let o = game.obj(**id);
                    o.controller == s && game.has_type(**id, CardType::Land) && (!untapped || !o.tapped)
                })
                .count() as f32
        };
        let poison = |s: Seat| {
            game.player(s).counters.iter().filter(|(n, _)| n == "poison").map(|(_, v)| *v).sum::<i32>()
        };
        let (me, them) = (game.player(seat), game.player(opp));
        let pool = |s: Seat| game.player(s).mana_pool.total() as f32;
        g.extend([
            game.turn as f32 / 10.0,
            me.life as f32 / 20.0,
            them.life as f32 / 20.0,
            me.hand.len() as f32 / 7.0,
            them.hand.len() as f32 / 7.0,
            me.library.len() as f32 / 40.0,
            them.library.len() as f32 / 40.0,
            me.graveyard.len() as f32 / 10.0,
            them.graveyard.len() as f32 / 10.0,
            lands(seat, true) / 5.0,
            lands(opp, true) / 5.0,
            lands(seat, false) / 5.0,
            lands(opp, false) / 5.0,
            me.lands_played as f32,
            (game.active == Some(seat)) as u8 as f32,
            (game.priority == Some(seat)) as u8 as f32,
            game.stack.len() as f32 / 3.0,
            game.stack.last().is_some_and(|s| s.controller != seat) as u8 as f32,
            poison(seat) as f32 / 10.0,
            poison(opp) as f32 / 10.0,
            pool(seat) / 3.0,
            game.exile.len() as f32 / 10.0,
        ]);
        let mut step = [0f32; 13];
        step[step_index(game.step)] = 1.0;
        g.extend(step);
        let mut kind = [0f32; 13];
        kind[query_index(q)] = 1.0;
        g.extend(kind);
        let ref_mana = |s: Seat| {
            let mut out = [0f32; 6];
            for &id in game.battlefield.iter() {
                let o = game.obj(id);
                if o.controller != s || o.tapped {
                    continue;
                }
                if game.has_type(id, CardType::Creature) && o.sick && !game.has_ability(id, &AbilityDef::HasteAbility)
                {
                    continue;
                }
                let mut can = [false; 6];
                for ab in &o.def.abilities {
                    if let Some(m) = ab.mana() {
                        for ci in 0..5 {
                            if m.colored[ci] > 0 {
                                can[ci] = true;
                            }
                        }
                        if m.colorless > 0 {
                            can[5] = true;
                        }
                    }
                }
                for ci in 0..6 {
                    if can[ci] {
                        out[ci] += 1.0 / 3.0;
                    }
                }
            }
            out
        };
        let ref_clock = |atk: Seat, def_s: Seat| {
            let mut p = 0i32;
            for &id in game.battlefield.iter() {
                let o = game.obj(id);
                if o.controller == atk
                    && o.attacking.is_some()
                    && !o.blocked
                    && game.has_type(id, CardType::Creature)
                {
                    p += game.power_toughness(id).0.max(0);
                }
            }
            let life = game.player(def_s).life.max(1) as f32;
            (p as f32 / life).min(2.0)
        };
        g.extend(ref_mana(seat));
        g.extend(ref_mana(opp));
        g.push(ref_clock(opp, seat));
        g.push(ref_clock(seat, opp));
        let top_targets_me = game.stack.last().is_some_and(|s| {
            s.targets.iter().flatten().any(|t| match *t {
                Target::Player(p) => p == seat,
                Target::Obj(oid) => (oid.0 as usize) < game.objs.len() && game.obj(oid).controller == seat,
            })
        });
        let top_is_spell = game.stack.last().is_some_and(|s| s.ability.is_none());
        g.push(top_targets_me as u8 as f32);
        g.push(top_is_spell as u8 as f32);
        g.extend(opponent_archetype_features(game, seat));
        let opp_untapped = lands(opp, true);
        let opp_total = lands(opp, false);
        let opp_draw_go = (game.active != Some(opp)
            && opp_untapped >= 2.0
            && them.spells_cast_last_turn == 0
            && !them.hand.is_empty()) as u8 as f32;
        let opp_open_frac = if opp_total > 0.0 { opp_untapped / opp_total } else { 0.0 };
        let tempo_life = (((them.life_lost + them.life_lost_last_turn) - (me.life_lost + me.life_lost_last_turn))
            as f32
            / 10.0)
            .clamp(-2.0, 2.0);
        g.extend([
            (me.spells_cast as f32 / 3.0).min(2.0),
            (them.spells_cast as f32 / 3.0).min(2.0),
            (them.spells_cast_last_turn as f32 / 3.0).min(2.0),
            (them.expended as f32 / 6.0).min(2.0),
            (me.expended as f32 / 6.0).min(2.0),
            opp_draw_go,
            opp_open_frac,
            tempo_life,
        ]);
        for &mc in &me.mana_pool.colored {
            g.push(mc as f32 / 4.0);
        }
        g.push(me.mana_pool.colorless as f32 / 4.0);
        let gy_counts = |gy: &[ObjId]| -> [f32; 4] {
            let (mut cr, mut is_cnt, mut ld, mut ot) = (0u32, 0u32, 0u32, 0u32);
            for &gid in gy {
                let types = &game.obj(gid).def.types;
                if types.contains(&CardType::Creature) {
                    cr += 1;
                } else if types.contains(&CardType::Instant) || types.contains(&CardType::Sorcery) {
                    is_cnt += 1;
                } else if types.contains(&CardType::Land) {
                    ld += 1;
                } else {
                    ot += 1;
                }
            }
            [cr as f32 / 8.0, is_cnt as f32 / 8.0, ld as f32 / 8.0, ot as f32 / 8.0]
        };
        g.extend(gy_counts(&me.graveyard));
        g.extend(gy_counts(&them.graveyard));
        g.push((game.stack.len() as f32 / 6.0).clamp(0.0, 1.0));
        g.push((them.mana_pool.total() as f32 / 6.0).clamp(0.0, 1.0));
        let flags = BoardLayerFlags::scan(game);
        encode_global_v6_tail(game, seat, opp, &flags, &mut g);
        g
    }

    fn assert_obs_bit_exact(fast: &Obs, slow: &Obs, ctx: &str) {
        let bits = |xs: &[f32]| -> Vec<u32> { xs.iter().map(|v| v.to_bits()).collect() };
        assert_eq!(bits(&fast.glob), bits(&slow.glob), "{ctx}: glob mismatch");
        assert_eq!(bits(&fast.ents), bits(&slow.ents), "{ctx}: ents mismatch");
        assert_eq!(fast.ent_ids, slow.ent_ids, "{ctx}: ent_ids mismatch");
        assert_eq!(fast.ent_rel_idx, slow.ent_rel_idx, "{ctx}: ent_rel_idx mismatch");
        assert_eq!(fast.ent_rel_type, slow.ent_rel_type, "{ctx}: ent_rel_type mismatch");
        assert_eq!(bits(&fast.acts), bits(&slow.acts), "{ctx}: acts mismatch");
        assert_eq!(fast.act_ids, slow.act_ids, "{ctx}: act_ids mismatch");
        assert_eq!(fast.act_ent_idx, slow.act_ent_idx, "{ctx}: act_ent_idx mismatch");
        assert_eq!(fast.hash128(), slow.hash128(), "{ctx}: hash128 mismatch");
    }

    fn ref_observe(game: &Game, seat: Seat, q: &Query, cands: &[Answer]) -> Obs {
        let mut o = observe(game, seat, q, cands);
        o.glob = ref_global(game, seat, q);
        let playable: &[ObjId] = match q {
            Query::Priority { playable } => playable,
            _ => &[],
        };
        let entries = build_ent_entries(game, seat);
        o.ents.clear();
        o.ent_ids.clear();
        let mut stack_tok: Vec<(ObjId, u8)> = Vec::new();
        let mut obj_tok: Vec<(ObjId, u8)> = Vec::new();
        let mut top_stack_tok: Option<u8> = None;
        for (idx, e) in entries.iter().enumerate() {
            match e {
                EntEntry::VirtualStack(is_moding, pos) => {
                    let s = if *is_moding {
                        game.moding.as_ref().unwrap()
                    } else {
                        game.resolving_item.as_ref().unwrap()
                    };
                    let (feat, cid) = stack_entity(game, seat, s, *pos, BUCKETS as usize);
                    o.ents.extend(feat);
                    o.ent_ids.push(cid);
                    if *pos == 0 {
                        top_stack_tok = Some(idx as u8);
                    }
                    if s.ability.is_none() && !stack_tok.iter().any(|(k, _)| *k == s.card) {
                        stack_tok.push((s.card, idx as u8));
                    }
                }
                EntEntry::Stack(si, pos) => {
                    let s = &game.stack[*si];
                    let (feat, cid) = stack_entity(game, seat, s, *pos, BUCKETS as usize);
                    o.ents.extend(feat);
                    o.ent_ids.push(cid);
                    if *pos == 0 {
                        top_stack_tok = Some(idx as u8);
                    }
                    if s.ability.is_none() && !stack_tok.iter().any(|(k, _)| *k == s.card) {
                        stack_tok.push((s.card, idx as u8));
                    }
                }
                EntEntry::Obj(id) => {
                    o.ents.extend(ref_entity(game, seat, *id, playable, false));
                    o.ent_ids.push(card_id(&game.obj(*id).def.name));
                    if !obj_tok.iter().any(|(k, _)| *k == *id) {
                        obj_tok.push((*id, idx as u8));
                    }
                }
                EntEntry::Group(rep, members) => {
                    let mut feat = ref_entity(game, seat, *rep, playable, false);
                    feat[61] = (members.len() as f32 / 4.0).clamp(0.0, 4.0);
                    if feat[47] == 0.0 && members.iter().any(|m| playable.contains(m)) {
                        feat[47] = 1.0;
                    }
                    o.ents.extend(feat);
                    o.ent_ids.push(card_id(&game.obj(*rep).def.name));
                    for &mid in members {
                        if !obj_tok.iter().any(|(k, _)| *k == mid) {
                            obj_tok.push((mid, idx as u8));
                        }
                    }
                }
            }
        }
        let find_tok = |oid: ObjId| -> Option<u8> {
            if (oid.0 as usize) < game.objs.len() && game.obj(oid).zone == Zone::Stack {
                stack_tok
                    .iter()
                    .find(|(k, _)| *k == oid)
                    .or_else(|| obj_tok.iter().find(|(k, _)| *k == oid))
                    .map(|(_, v)| *v)
            } else {
                obj_tok
                    .iter()
                    .find(|(k, _)| *k == oid)
                    .or_else(|| stack_tok.iter().find(|(k, _)| *k == oid))
                    .map(|(_, v)| *v)
            }
        };
        o.acts.clear();
        o.act_ids.clear();
        o.act_ent_idx.clear();
        for (i, a) in cands.iter().enumerate() {
            let (f, id, ae) = ref_action(game, seat, q, a, i, i == 0, playable, top_stack_tok, &find_tok);
            o.acts.extend(f);
            o.act_ids.push(id);
            o.act_ent_idx.push(ae);
        }
        o
    }

    #[test]
    fn observe_fast_path_is_bit_exact_across_duel_and_layer_effects() {
        let db = playmat_engine::cards();
        let d0 = Deck::parse(
            "red_white",
            "12 Mountain\n12 Plains\n8 Lightning Strike\n8 Shock\n8 Grizzly Bears\n6 Serra Angel\n6 Glorious Anthem\n",
        );
        let d1 = Deck::parse(
            "blue_green",
            "12 Island\n12 Forest\n8 Cancel\n8 Unsummon\n8 Llanowar Elves\n6 Air Elemental\n6 Giant Growth\n",
        );
        let mut game = new_duel(&db, [&d0, &d1], 42, 0).expect("new_duel");
        struct ParityDecider {
            inner: Table,
            checked: usize,
        }
        impl Decider for ParityDecider {
            fn answer(&mut self, game: &Game, seat: Seat, q: &Query) -> Answer {
                let ans = self.inner.answer(game, seat, q);
                let cands = candidates(game, seat, q, &ans, 24);
                for s in [0usize, 1usize] {
                    let fast = observe(game, s, q, &cands);
                    let slow = ref_observe(game, s, q, &cands);
                    assert_obs_bit_exact(&fast, &slow, &format!("turn {} step {:?} seat {s}", game.turn, game.step));
                }
                self.checked += 1;
                ans
            }
            fn stopped(&self) -> bool {
                self.inner.stopped()
            }
        }
        let mut pd = ParityDecider { inner: Table::new(vec![None, None]), checked: 0 };
        rules::play_from_priority(&mut game, &mut pd, 10);
        assert!(pd.checked >= 20, "expected >= 20 decisions checked, got {}", pd.checked);

        // Also test continuous-effect edge cases: +1/+1 counters, keyword counters, switched boosts, grants,
        // lost_until_eot, color_overrides, and stack-spell targeting!
        let mut g2 = new_duel(&db, [&d0, &d1], 99, 0).expect("new_duel 2");
        let hand_c0: Vec<ObjId> = g2
            .player(0)
            .hand
            .iter()
            .copied()
            .filter(|id| g2.obj(*id).def.types.contains(&CardType::Creature))
            .collect();
        if let Some(&cid) = hand_c0.first() {
            g2.player_mut(0).hand.retain(|x| *x != cid);
            g2.obj_mut(cid).zone = Zone::Battlefield;
            std::sync::Arc::make_mut(&mut g2.battlefield).push(cid);
            g2.obj_mut(cid).add_counters("+1/+1", 2);
            g2.obj_mut(cid).add_counters("flying", 1);
            let zcc = g2.obj(cid).zcc;
            std::sync::Arc::make_mut(&mut g2.boosts).push(Boost {
                target: cid,
                zcc,
                power: 3,
                toughness: -1,
                switch: true,
                noncreature_too: false,
                until_end_of_turn: true,
                until_turn_of: None,
            });
            std::sync::Arc::make_mut(&mut g2.grants).push(Grant {
                target: cid,
                zcc,
                ability: AbilityDef::TrampleAbility,
                until_end_of_turn: true,
                until_turn_of: None,
            });
            g2.color_overrides.push((cid, zcc, vec![Color::B, Color::G], false, true));
            let q = Query::Target { players: vec![0, 1], objs: vec![cid], required: true };
            let cands = vec![Answer::Obj(cid), Answer::Player(1)];
            let fast = observe(&g2, 0, &q, &cands);
            let slow = ref_observe(&g2, 0, &q, &cands);
            assert_obs_bit_exact(&fast, &slow, "synthetic boosts+grants+color_overrides");

            g2.lost_until_eot.push((cid, zcc, AbilityDef::FlyingAbility, g2.turn));
            let fast2 = observe(&g2, 0, &q, &cands);
            let slow2 = ref_observe(&g2, 0, &q, &cands);
            assert_obs_bit_exact(&fast2, &slow2, "synthetic lost_until_eot");
        }
    }

    #[test]
    fn card_registry_32k_zero_collisions_and_cross_language_parity() {
        assert_eq!(registry_32k().len(), 16_483, "canonical registry must hold all 16,483 verified cards");
        let mut seen_32k = std::collections::HashSet::with_capacity(16_483);
        for (idx, line) in CARD_REGISTRY_32K_RAW.lines().enumerate() {
            let name = line.trim_end_matches('\r');
            let id32 = card_id_for_buckets(name, BUCKETS_32K);
            assert_eq!(id32, (idx + 1) as u32, "registry index mismatch for {name}");
            assert!((1..=16_483).contains(&id32));
            assert!(seen_32k.insert(id32), "collision on {name} -> {id32}");
            assert_eq!(card_id_for_buckets(name, BUCKETS as usize), card_id(name));
        }
        assert_eq!(seen_32k.len(), 16_483);

        // Exact cross-language parity with Python `card_id_32k` & `card_id` (FNV-1a 64-bit + registry lookup)
        let cases: &[(&str, u32, u32)] = &[
            ("", 0, 0),
            ("+2 Mace", 1, 293),
            ("Iron Fist, Living Weapon", 8242, 2436),
            ("Zurgo's Vanguard", 16483, 1005),
            ("Soldier Token", 27905, 4009),
            ("Treasure Token", 26837, 3710),
            ("Synthetic Mythic X", 32206, 451),
        ];
        for &(name, exp_32k, exp_4k) in cases {
            assert_eq!(card_id_for_buckets(name, BUCKETS_32K), exp_32k, "32k mismatch for {name:?}");
            assert_eq!(card_id_for_buckets(name, BUCKETS as usize), exp_4k, "4k mismatch for {name:?}");
            assert_eq!(card_id(name), exp_4k, "legacy card_id mismatch for {name:?}");
            if exp_32k > 16_483 {
                assert!((24_577..=32_767).contains(&exp_32k), "fallback band out of range: {exp_32k}");
            }
        }

        // Verify `observe_for(..., 32768)` produces exact 32k entity/action IDs while keeping feature floats identical
        let db = playmat_engine::cards();
        let d0 = Deck::parse("red", "24 Mountain\n36 Shock\n");
        let d1 = Deck::parse("green", "24 Forest\n36 Grizzly Bears\n");
        let mut g = new_duel(&db, [&d0, &d1], 5, 0).expect("duel");
        g.turn = 1;
        g.step = Some(Step::PrecombatMain);
        g.active = Some(0);
        g.priority = Some(0);
        let playable = rules::playable(&g, 0);
        let hand_obj = g.player(0).hand[0];
        let q = Query::Priority { playable };
        let cands = vec![Answer::Bool(false), Answer::Obj(hand_obj)];
        let o4 = observe_for(&g, 0, &q, &cands, BUCKETS as usize);
        let o32 = observe_for(&g, 0, &q, &cands, BUCKETS_32K);
        assert_eq!(o4.glob, o32.glob);
        assert_eq!(o4.ents, o32.ents);
        assert_eq!(o4.acts, o32.acts);
        assert_ne!(o4.hash128(), o32.hash128(), "4k and 32k observations must hash to disjoint EvalCache keys");
        assert!(o32.ent_ids.iter().all(|&id| (1..=16_483).contains(&id)));
        assert_eq!(o32.act_ids[0], 0);
        assert!((1..=16_483).contains(&o32.act_ids[1]));
    }

    #[test]
    fn obsv5_hand_preservation_grouping_k3_edges_and_blind_queries() {
        use playmat_engine::state::{StackItem, Target};

        let db = playmat_engine::cards();
        let d0 = Deck::parse("red", "24 Mountain\n36 Shock\n");
        let d1 = Deck::parse("white", "24 Plains\n36 Grizzly Bears\n");
        let mut g = new_duel(&db, [&d0, &d1], 11, 0).expect("duel");
        g.turn = 3;
        g.step = Some(Step::PrecombatMain);
        g.active = Some(0);
        g.priority = Some(0);
        g.player_mut(0).mana_pool.colored[3] = 2; // 2 floating {R}
        g.player_mut(1).mana_pool.colored[0] = 3; // 3 opp floating {W}

        // 1. Spawn 90 vanilla 1/1 Soldier tokens (50 untapped, 40 tapped) + 8 basic Mountains + face-down exile card.
        // Verify hand cards & stack spell are NEVER truncated, tokens/basics group cleanly with group_count/4.0 in
        // ent[61], face-down exile stays hidden, and K=3 multi-target stack edges populate slots 0..3.
        let bear_def = db.get("Grizzly Bears").expect("Grizzly Bears CardDef");
        let mut soldier_def = (*bear_def).clone();
        soldier_def.name = "Soldier Token".to_string();
        soldier_def.types = vec![CardType::Creature];
        soldier_def.subtypes = vec!["Soldier".to_string()];
        soldier_def.colors = vec![Color::W];
        soldier_def.power = 1;
        soldier_def.toughness = 1;
        soldier_def.abilities.clear();
        let soldier_arc = std::sync::Arc::new(soldier_def);
        let mut soldier_ids = Vec::new();
        for idx in 0..90 {
            let tid = g.create_obj(std::sync::Arc::clone(&soldier_arc), 1, Zone::Battlefield);
            let tobj = g.obj_mut(tid);
            tobj.token = true;
            tobj.tapped = idx >= 50;
            tobj.sick = false;
            tobj.entered_turn = 1;
            std::sync::Arc::make_mut(&mut g.battlefield).push(tid);
            soldier_ids.push(tid);
        }

        let mtn_def = db.get("Mountain").expect("Mountain CardDef");
        let mut mtn_ids = Vec::new();
        for _ in 0..8 {
            let mid = g.create_obj(std::sync::Arc::clone(&mtn_def), 0, Zone::Battlefield);
            g.obj_mut(mid).entered_turn = 3;
            std::sync::Arc::make_mut(&mut g.battlefield).push(mid);
            mtn_ids.push(mid);
        }

        // Put 3 distinct non-grouped creatures on battlefield to serve as 3 targets of a stack spell
        let mut target_bears = Vec::new();
        for i in 0..3 {
            let bid = g.create_obj(std::sync::Arc::clone(&bear_def), 1, Zone::Battlefield);
            g.obj_mut(bid).entered_turn = if i == 0 { 3 } else { 1 };
            std::sync::Arc::make_mut(&mut g.battlefield).push(bid);
            target_bears.push(bid);
        }

        // Face-down exiled card owned by opponent: must NOT appear in entities
        let shock_def = db.get("Shock").expect("Shock CardDef");
        let fd_exile = g.create_obj(std::sync::Arc::clone(&shock_def), 1, Zone::Exile);
        g.obj_mut(fd_exile).exiled_face_down = true;
        std::sync::Arc::make_mut(&mut g.exile).push(fd_exile);

        // Put 1 spell on stack targeting all 3 bears (`K = 3` multi-target edge test) + X=3
        let stack_card = g.create_obj(std::sync::Arc::clone(&shock_def), 0, Zone::Stack);
        let mut sp = StackItem::spell(stack_card, 0);
        sp.x = 3;
        sp.targets = vec![vec![
            Target::Obj(target_bears[0]),
            Target::Obj(target_bears[1]),
            Target::Obj(target_bears[2]),
        ]];
        std::sync::Arc::make_mut(&mut g.stack).push(sp);

        let hand_len = g.player(0).hand.len();
        assert!(hand_len >= 5);
        let q_prio = Query::Priority { playable: vec![mtn_ids[0]] };
        let cands_prio = vec![Answer::Bool(false), Answer::Obj(soldier_ids[10]), Answer::Obj(mtn_ids[5])];
        let o = observe_for(&g, 0, &q_prio, &cands_prio, BUCKETS_32K);

        assert_eq!(o.glob.len(), GLOB_F);
        assert_eq!(o.ents.len(), o.n_ents() * ENT_F);
        assert_eq!(o.acts.len(), o.n_acts() * ACT_F);
        assert_eq!(o.ent_rel_idx.len(), o.n_ents() * REL_K);
        assert_eq!(o.ent_rel_type.len(), o.n_ents() * REL_K);
        assert!(o.n_ents() <= MAX_ENT, "n_ents {} exceeded MAX_ENT {}", o.n_ents(), MAX_ENT);

        // Fast & reference parity on the full 90-token + K=3 + grouped state
        let o_ref = ref_observe(&g, 0, &q_prio, &cands_prio);
        let o_4k = observe(&g, 0, &q_prio, &cands_prio);
        assert_obs_bit_exact(&o_4k, &o_ref, "90-token Go-Wide + K=3 stack edges");

        // Token 0 is the top stack item: stack_pos_from_top=1.0, is_top_of_stack=1.0, targets_opp=1.0, x=3/6=0.5
        assert_eq!(o.ents[3], 1.0, "token 0 must be stack item");
        assert_eq!(o.ents[56], 1.0);
        assert_eq!(o.ents[57], 1.0);
        assert_eq!(o.ents[58], 0.0);
        assert_eq!(o.ents[59], 1.0);
        assert!((o.ents[60] - 0.5).abs() < 1e-6);
        // K=3 edges on stack token 0 must resolve to the 3 distinct Grizzly Bears entity indices with type 1
        assert_eq!(&o.ent_rel_type[0..3], &[1, 1, 1]);
        let b_toks = &o.ent_rel_idx[0..3];
        assert!(b_toks.iter().all(|&ti| (ti as usize) < o.n_ents()));
        assert_ne!(b_toks[0], b_toks[1]);
        assert_ne!(b_toks[1], b_toks[2]);
        assert_eq!(o.ents[b_toks[0] as usize * ENT_F + 62], 1.0, "first bear entered_this_turn must be 1.0");
        assert_eq!(o.ents[b_toks[1] as usize * ENT_F + 62], 0.0, "second bear entered earlier turn");

        // All observer hand cards are preserved right after stack
        let hand_tokens = (0..o.n_ents()).filter(|&i| o.ents[i * ENT_F + 1] == 1.0).count();
        assert_eq!(hand_tokens, hand_len, "all observer hand cards must survive 90-token Go-Wide board");

        // Face-down exiled card must not leak into entities
        let exile_tokens = (0..o.n_ents()).filter(|&i| o.ents[i * ENT_F + 5] == 1.0).count();
        assert_eq!(exile_tokens, 0, "face-down exile card must never appear in Obs entities");

        // Grouped 50 untapped Soldiers -> clamp(50/4, 0, 4) = 4.0; 40 tapped Soldiers -> 4.0; 8 Mountains -> 8/4 = 2.0
        let soldier_id32 = card_id_for_buckets("Soldier Token", BUCKETS_32K);
        let mtn_id32 = card_id_for_buckets("Mountain", BUCKETS_32K);
        let soldier_groups: Vec<usize> = (0..o.n_ents()).filter(|&i| o.ent_ids[i] == soldier_id32).collect();
        assert_eq!(soldier_groups.len(), 2, "50 untapped + 40 tapped Soldiers must collapse into 2 grouped tokens");
        assert_eq!(o.ents[soldier_groups[0] * ENT_F + 61], 4.0);
        assert_eq!(o.ents[soldier_groups[1] * ENT_F + 61], 4.0);
        let mtn_groups: Vec<usize> =
            (0..o.n_ents()).filter(|&i| o.ent_ids[i] == mtn_id32 && o.ents[i * ENT_F + 2] == 1.0).collect();
        assert_eq!(mtn_groups.len(), 1, "8 identical untapped Mountains must collapse into 1 grouped token");
        assert_eq!(o.ents[mtn_groups[0] * ENT_F + 61], 2.0);
        // Non-rep member IDs map `act_ent_idx` to their group's representative token!
        assert!(soldier_groups.contains(&(o.act_ent_idx[1] as usize)));
        assert_eq!(o.act_ent_idx[2] as usize, mtn_groups[0]);

        // Global tail [97..113]: floating {R}=2 -> glob[97+3]=0.5, stack_len=1 -> glob[111]=1/6, opp_pool=3 -> glob[112]=0.5
        assert!((o.glob[100] - 0.5).abs() < 1e-6);
        assert!((o.glob[111] - (1.0 / 6.0)).abs() < 1e-6);
        assert!((o.glob[112] - 0.5).abs() < 1e-6);

        // 2. Blind query action encodings (`ACT_F` [65..77] + source binding)
        // (a) Query::Choice with color vs non-color creature type
        let q_choice = Query::Choice {
            message: "Choose a color or type".to_string(),
            choices: vec!["Red".to_string(), "Soldier".to_string()],
        };
        let c_choice = vec![Answer::Text("Red".to_string()), Answer::Text("Soldier".to_string())];
        let o_ch = observe_for(&g, 0, &q_choice, &c_choice, BUCKETS_32K);
        assert_eq!(o_ch.acts[68], 1.0, "Red must set WUBRGC R one-hot at act[68]");
        assert_eq!(o_ch.acts[71], 0.0);
        assert_eq!(o_ch.acts[72], 0.0);
        assert_eq!(o_ch.acts[ACT_F + 71], 1.0, "non-color Text must set is_choice_text at act[71]");
        assert_eq!(o_ch.acts[ACT_F + 72], 0.25);
        assert_eq!(o_ch.act_ent_idx[0], 0, "Choice with open stack item binds act_ent_idx to top stack token 0");
        assert_eq!(o_ch.act_ids[0], card_id_for_buckets("Shock", BUCKETS_32K));

        // (b) Query::ChooseMode (Shock on top of stack deals damage -> +0.5 tactical hint)
        let q_mode = Query::ChooseMode { modes: vec![0, 2] };
        let c_mode = vec![Answer::Mode(0), Answer::Mode(2)];
        let o_md = observe_for(&g, 0, &q_mode, &c_mode, BUCKETS_32K);
        assert_eq!(o_md.acts[72], 0.0);
        assert_eq!(o_md.acts[76], 0.5, "Shock damage effect -> +0.5 tactical hint");
        assert_eq!(o_md.acts[ACT_F + 72], 0.5);
        assert_eq!(o_md.act_ids[0], card_id_for_buckets("Shock", BUCKETS_32K));
        assert_eq!(o_md.act_ent_idx[0], 0);

        // (c) Query::PickTrigger
        let q_trig = Query::PickTrigger {
            count: 2,
            triggers: vec![
                (target_bears[0], "Draw a card".to_string()),
                (target_bears[1], "You lose 1 life".to_string()),
            ],
        };
        let c_trig = vec![Answer::Trigger(0), Answer::Trigger(1)];
        let o_tr = observe_for(&g, 0, &q_trig, &c_trig, BUCKETS_32K);
        assert_eq!(o_tr.acts[73], 1.0);
        assert_eq!(o_tr.acts[76], 0.5);
        assert_eq!(o_tr.act_ent_idx[0], b_toks[0]);
        assert_eq!(o_tr.acts[ACT_F + 73], 1.0);
        assert_eq!(o_tr.acts[ACT_F + 76], -0.5);
        assert_eq!(o_tr.act_ent_idx[1], b_toks[1]);

        // (d) Query::BlockTarget
        let q_bt = Query::BlockTarget { attackers: vec![target_bears[0], target_bears[2]] };
        let c_bt = vec![Answer::Obj(target_bears[0]), Answer::Obj(target_bears[2])];
        let o_bt = observe_for(&g, 0, &q_bt, &c_bt, BUCKETS_32K);
        assert_eq!(o_bt.acts[74], 1.0);
        assert_eq!(o_bt.act_ent_idx[0], b_toks[0]);
        assert_eq!(o_bt.acts[ACT_F + 74], 1.0);
        assert_eq!(o_bt.act_ent_idx[1], b_toks[2]);

        // (e) Query::YesNo
        let q_yn = Query::YesNo { message: "Grizzly Bears: Draw a card?".to_string() };
        let c_yn = vec![Answer::Bool(true), Answer::Bool(false)];
        let o_yn = observe_for(&g, 0, &q_yn, &c_yn, BUCKETS_32K);
        assert_eq!(o_yn.acts[75], 1.0);
        assert_eq!(o_yn.acts[ACT_F + 75], -1.0);
        assert_eq!(o_yn.acts[76], 0.5);
    }

    #[test]
    fn obsv6_big_mana_vehicle_pt_moding_gy_priority_log_counters_and_12d_belief_meta() {
        use playmat_engine::state::StackItem;

        assert_eq!(GLOB_F, 129);
        assert_eq!(ENT_F, 81);
        assert_eq!(ACT_F, 93);
        assert_eq!(BELIEF_META_F, 12);

        let db = playmat_engine::cards();
        let d0 = Deck::parse("green", "30 Forest\n30 Llanowar Elves\n");
        let d1 = Deck::parse("blue", "30 Island\n30 Cancel\n");
        let mut g = new_duel(&db, [&d0, &d1], 29, 0).expect("duel");
        g.turn = 4;
        g.step = Some(Step::PrecombatMain);
        g.active = Some(0);
        g.priority = Some(0);

        // Put 5 Forests + uncrewed Lumbering Worldwagon + 63-counter Mossborn Hydra + untapped 4/4 bear for Crew 4
        let forest_def = db.get("Forest").unwrap();
        for _ in 0..5 {
            let fid = g.create_obj(forest_def.clone(), 0, Zone::Battlefield);
            std::sync::Arc::make_mut(&mut g.battlefield).push(fid);
        }
        let wagon_def = db.get("Lumbering Worldwagon").expect("Lumbering Worldwagon");
        let wagon = g.create_obj(wagon_def, 0, Zone::Battlefield);
        std::sync::Arc::make_mut(&mut g.battlefield).push(wagon);

        let hydra_def = db.get("Mossborn Hydra").expect("Mossborn Hydra");
        let hydra = g.create_obj(hydra_def, 0, Zone::Battlefield);
        g.obj_mut(hydra).add_counters("+1/+1", 63);
        g.obj_mut(hydra).sick = false;
        std::sync::Arc::make_mut(&mut g.battlefield).push(hydra);

        // Bury Parhelion II under 24 basic Mountains in seat 0's graveyard: smart GY_TOP_K=16 + grouping must retain it!
        let parhelion_def = db.get("Parhelion II").expect("Parhelion II");
        let parhelion_gy = g.create_obj(parhelion_def.clone(), 0, Zone::Graveyard);
        g.player_mut(0).graveyard.push(parhelion_gy);
        let mtn_def = db.get("Mountain").unwrap();
        for _ in 0..24 {
            let mid = g.create_obj(mtn_def.clone(), 0, Zone::Graveyard);
            g.player_mut(0).graveyard.push(mid);
        }

        // Active `game.moding` spell: must appear as stack token 0 and bind ChooseMode!
        let shock_def = db.get("Shock").unwrap();
        let mod_card = g.create_obj(shock_def, 0, Zone::Stack);
        g.moding = Some(StackItem::spell(mod_card, 0));

        let q_mode = Query::ChooseMode { modes: vec![0] };
        let c_mode = vec![Answer::Mode(0)];
        let o = observe_for(&g, 0, &q_mode, &c_mode, BUCKETS_32K);
        let o_ref = ref_observe(&g, 0, &q_mode, &c_mode);
        let o_4k = observe(&g, 0, &q_mode, &c_mode);
        assert_obs_bit_exact(&o_4k, &o_ref, "obsv6 moding + Worldwagon + Hydra + GY Parhelion");

        // Token 0 is `game.moding` Shock, and ChooseMode action binds to token 0
        assert_eq!(o.ents[3], 1.0);
        assert_eq!(o.act_ent_idx[0], 0);
        assert_eq!(o.act_ids[0], card_id_for_buckets("Shock", BUCKETS_32K));

        // Uncrewed Lumbering Worldwagon sees dynamic power = 5 lands (`5/5 = 1.0`), crew_need = `4/6`, and `can_activate = 1.0`
        let wagon_id32 = card_id_for_buckets("Lumbering Worldwagon", BUCKETS_32K);
        let wi = o.ent_ids.iter().position(|&x| x == wagon_id32).expect("Worldwagon entity");
        assert!((o.ents[wi * ENT_F + 17] - 1.0).abs() < 1e-5, "Worldwagon power with 5 lands must be 5/5=1.0");
        assert!((o.ents[wi * ENT_F + 72] - (4.0 / 6.0)).abs() < 1e-5);
        assert_eq!(o.ents[wi * ENT_F + 63], 1.0, "Worldwagon Crew 4 must show activatable when 64/64 Hydra is untapped");

        // Mossborn Hydra with 63 +1/+1 counters is log-clamped (`ln(64)/ln(4) = 3.0`), never unbounded 21.0
        let hydra_id32 = card_id_for_buckets("Mossborn Hydra", BUCKETS_32K);
        let hi = o.ent_ids.iter().position(|&x| x == hydra_id32).expect("Hydra entity");
        assert!((o.ents[hi * ENT_F + 25] - 3.0).abs() < 1e-4, "got {}", o.ents[hi * ENT_F + 25]);

        // Parhelion II survived 24 milled Mountains via GY grouping + Vehicle priority, and glob[123] == 8/8 = 1.0
        let par_id32 = card_id_for_buckets("Parhelion II", BUCKETS_32K);
        assert!(o.ent_ids.contains(&par_id32), "Parhelion II must survive smart GY_TOP_K=16 + grouping");
        assert!((o.glob[123] - 1.0).abs() < 1e-5, "glob[123] must report Parhelion II MV 8/8=1.0");

        // Library tutor `Query::Cards` exposes produced mana colors [W,U,B,R,G,C] in act[77..83] even when card is in library
        let lib_forest = g.create_obj(forest_def, 0, Zone::Library);
        let lib_mtn = g.create_obj(mtn_def, 0, Zone::Library);
        let q_cards = Query::Cards { objs: vec![lib_forest, lib_mtn], required: true };
        let o_tut = observe_for(&g, 0, &q_cards, &[Answer::Obj(lib_forest), Answer::Obj(lib_mtn)], BUCKETS_32K);
        assert_eq!(o_tut.acts[77 + 4], 0.5, "Forest tutor candidate must set G mana at act[81]");
        assert_eq!(o_tut.acts[ACT_F + 77 + 3], 0.5, "Mountain tutor candidate must set R mana at act[80]");

        // 12-dim belief_meta: opponent untapped mana dork + 2 Islands = 3 usable mana -> Cancel (MV 3) is playable instant now!
        g.player_mut(1).hand.clear();
        let cancel_id = g.create_obj(db.get("Cancel").unwrap(), 1, Zone::Hand);
        let opp_par = g.create_obj(parhelion_def, 1, Zone::Hand);
        let opp_elf_hand = g.create_obj(db.get("Llanowar Elves").unwrap(), 1, Zone::Hand);
        g.player_mut(1).hand.extend([cancel_id, opp_par, opp_elf_hand]);
        for _ in 0..2 {
            let isl = g.create_obj(db.get("Island").unwrap(), 1, Zone::Battlefield);
            std::sync::Arc::make_mut(&mut g.battlefield).push(isl);
        }
        let opp_dork = g.create_obj(db.get("Llanowar Elves").unwrap(), 1, Zone::Battlefield);
        g.obj_mut(opp_dork).sick = false;
        std::sync::Arc::make_mut(&mut g.battlefield).push(opp_dork);
        let bm = belief_meta(&g, 0, 3);
        assert_eq!(bm[0], 1.0, "has_counter");
        assert_eq!(bm[5], 1.0, "2 Islands + 1 non-sick Elf = 3 usable mana -> MV-3 Cancel is playable instant now");
        assert_eq!(bm[8], 1.0, "has_ramp_or_dork");
        assert_eq!(bm[9], 1.0, "has_gy_or_vehicle (Parhelion II)");
        assert_eq!(bm[10], 1.0, "has_big_mana_bomb (MV >= 5)");
        assert_eq!(bm[11], 1.0, "has_artifact_enchantment_pw");
    }
}
