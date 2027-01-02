//! The quick answers: what a seat says when nothing is searched. Searches play their games out with these, for
//! both seats, so they must be cheap and never get stuck (the engine asks again after an answer it can't use, and
//! the search's answer budget ends any loop).

use crate::eval;
use playmat_engine::card::{AbilityDef, CardType, CostDef, EffectDef, ManaCost};
use playmat_engine::decide::{Answer, Query};
use playmat_engine::rules;
use playmat_engine::state::{Game, Obj, ObjId, Seat, Step, Target, Zone};
use std::collections::HashMap;
use std::sync::Arc;

/// Effects whose text says they hurt what they target
const HARMFUL: [&str; 22] = [
    "destroy",
    "exile",
    "damage",
    "to its owner's hand",
    "tap target",
    "counter target",
    "sacrifice",
    "fights",
    "fight ",
    "loses",
    "lose ",
    "discard",
    "gets -",
    "get -",
    "-1/-1",
    "can't block",
    "shuffles it into",
    "into its owner's library",
    "on top of its owner's library",
    "on the bottom of its owner's library",
    "gain control of",
    "gains control of",
];

const HARMFUL_PERM_COUNTERS: [&str; 17] = [
    "-1/-1", "stun", "finality", "blight", "slime", "doom", "age", "rust", "ice", "bribery", "bounty", "hit", "prey",
    "quarry", "void", "flood", "mire",
];

const HARMFUL_PLAYER_COUNTERS: [&str; 2] = ["poison", "rad"];

/// Living opponents of `seat` (excluding eliminated players and allies).
pub fn living_opponents(game: &Game, seat: Seat) -> Vec<Seat> {
    (0..game.players.len())
        .filter(|&s| !game.is_ally(seat, s) && !game.player(s).lost && game.player(s).life > 0)
        .collect()
}

/// Best opponent to attack or target among `players`: fewest untapped blockers, then lowest life, then most permanents.
pub fn best_attack_target(game: &Game, seat: Seat, players: &[Seat]) -> Option<Seat> {
    players
        .iter()
        .copied()
        .filter(|&p| !game.is_ally(seat, p) && !game.player(p).lost && game.player(p).life > 0)
        .max_by_key(|&p| {
            let blockers = game
                .battlefield
                .iter()
                .filter(|&&id| {
                    let o = game.obj(id);
                    o.controller == p && !o.tapped && game.has_type(id, CardType::Creature)
                })
                .count();
            let perms = game.battlefield.iter().filter(|&&id| game.obj(id).controller == p).count();
            (std::cmp::Reverse(blockers), std::cmp::Reverse(game.player(p).life), perms)
        })
}

fn effects_have_proliferate(effects: &[EffectDef]) -> bool {
    effects.iter().any(|e| match e {
        EffectDef::ProliferateEffect => true,
        EffectDef::ConditionalOneShotEffect { effect, otherwise, also, .. } => {
            effect.as_deref().is_some_and(|x| effects_have_proliferate(std::slice::from_ref(x)))
                || otherwise.as_deref().is_some_and(|x| effects_have_proliferate(std::slice::from_ref(x)))
                || effects_have_proliferate(also)
        }
        EffectDef::CardEffect { handler, .. } => format!("{handler:?}").to_ascii_lowercase().contains("proliferate"),
        _ => false,
    })
}

fn item_is_proliferate(game: &Game, item: &playmat_engine::state::StackItem) -> bool {
    let def = game.item_def(item);
    match item.ability {
        Some((i, _)) => def.abilities.get(i).is_some_and(|a| {
            if let Some((rule, effects, ..)) = a.activated() {
                let after = rule.split_once(':').map_or(rule, |(_, r)| r);
                effects_have_proliferate(effects) || after.to_ascii_lowercase().contains("proliferate")
            } else {
                format!("{a:?}").to_ascii_lowercase().contains("proliferate")
            }
        }),
        None => {
            effects_have_proliferate(&def.spell.effects) || def.spell.rule.to_ascii_lowercase().contains("proliferate")
        }
    }
}

/// True when the currently resolving or top-of-stack item is proliferating.
pub fn is_proliferating(game: &Game) -> bool {
    game.resolving_item.as_ref().is_some_and(|i| item_is_proliferate(game, i))
        || game.stack.last().is_some_and(|i| item_is_proliferate(game, i))
}

/// Score proliferating `target` for `seat`. Positive = good to add another counter, negative/zero = skip.
pub fn proliferate_score(game: &Game, seat: Seat, target: Target) -> i64 {
    match target {
        Target::Obj(id) => {
            let o = game.obj(id);
            let mine = game.is_ally(seat, o.controller);
            let is_creature = game.has_type(id, CardType::Creature);
            let toughness = if is_creature { game.power_toughness(id).1 } else { 0 };
            let mut total = 0i64;
            for (kind, count) in &o.counters {
                if *count <= 0 {
                    continue;
                }
                let lower = kind.to_ascii_lowercase();
                let is_harmful = HARMFUL_PERM_COUNTERS.iter().any(|&h| lower == h || lower.contains(h));
                if is_harmful {
                    let kills = lower == "-1/-1" && is_creature && toughness <= 1;
                    let mag = if kills { 500 } else { 200 };
                    total += if mine { -mag } else { mag };
                } else {
                    total += if mine { 100 } else { -150 };
                }
            }
            total
        }
        Target::Player(p) => {
            let mine = game.is_ally(seat, p);
            let mut total = 0i64;
            for (kind, count) in &game.player(p).counters {
                if *count <= 0 {
                    continue;
                }
                let lower = kind.to_ascii_lowercase();
                let is_harmful = HARMFUL_PLAYER_COUNTERS.iter().any(|&h| lower == h);
                if is_harmful {
                    total += if mine { -300 } else { 250 };
                } else {
                    total += if mine { 150 } else { -150 };
                }
            }
            total
        }
    }
}

fn ability_creates_tokens_safely(def: &playmat_engine::card::CardDef, i: usize, game: &Game, seat: Seat) -> bool {
    let Some((rule, effects, _, costs, _)) = def.abilities.get(i).and_then(|a| a.activated()) else {
        return false;
    };
    let after = rule.split_once(':').map_or(rule, |(_, r)| r).to_ascii_lowercase();
    let eff_dbg = format!("{effects:?}");
    let creates = eff_dbg.contains("CreateTokenEffect") || after.contains("create ");
    if !creates {
        return false;
    }
    let mut mana_needed = 0u32;
    for c in costs {
        match c {
            CostDef::TapSourceCost | CostDef::UntapSourceCost => {}
            CostDef::ManaCost { cost } => {
                if let Ok(mc) = ManaCost::parse(cost) {
                    mana_needed += mc.generic + mc.colorless + mc.colored.iter().sum::<u32>();
                }
            }
            _ => return false,
        }
    }
    mana_needed <= usable_mana_total(game, seat)
}

#[derive(Default)]
pub struct Policy {
    /// whether a spell or ability (by its card, and ability) hurts its targets
    harmful: HashMap<(usize, Option<usize>), bool>,
    /// blockers declared this combat, so a refused block isn't tried again
    tried_blockers: Vec<ObjId>,
    blocker: Option<ObjId>,
    /// the game at the last priority question, roughly, and what was played then: a play that comes straight back
    /// to the same priority (a cancelled cast) isn't tried again until something changes
    last: Option<(Progress, Option<ObjId>)>,
    banned: Vec<ObjId>,
    /// the stronger answers (`Config::playout` 2): instant-speed play, abilities, removal and burn by the effect
    v2: bool,
    /// optional Forge-inspired AI playbook guiding this seat's heuristics
    playbook: Option<Arc<crate::playbook::Playbook>>,
}

#[derive(Clone, PartialEq, Eq)]
struct Progress([u64; 9]);

/// A yes/no question the AI always declines, as Java's `Outcome.AIDontUseIt` makes `ComputerPlayer.chooseUse` say no:
/// replicate's "Pay N times Replicate {1} ?" (`ReplicateAbility`), which is asked again after each yes and never
/// checks the mana for the copies (game 5b6e1d86 on 2026-11-16: an AI that said yes was asked forever)
pub fn declines(message: &str) -> bool {
    message.starts_with("Pay ") && message.contains(" Replicate ")
}

/// Parse a leading "Pay <N> life ..." prompt (e.g. Phyrexian "Pay 2 life instead of {W}?" or life attack taxes).
fn life_payment_amount(message: &str) -> Option<i32> {
    let trimmed = message.trim_start();
    let rest = trimmed.strip_prefix("Pay ").or_else(|| trimmed.strip_prefix("pay "))?;
    let mut parts = rest.split_whitespace();
    let n: i32 = parts.next()?.parse().ok()?;
    let unit = parts.next()?;
    (n > 0 && unit.trim_end_matches(|c: char| !c.is_ascii_alphabetic()).eq_ignore_ascii_case("life")).then_some(n)
}

fn cost_button_life_payment(game: &Game, text: &str) -> Option<i32> {
    if let Some(n) = life_payment_amount(text) {
        return Some(n);
    }
    let lower = text.trim().to_ascii_lowercase();
    if lower.starts_with("pay life equal to its power") {
        let p = game
            .unpaid
            .and_then(|i| game.stack.get(i))
            .or(game.resolving_item.as_ref())
            .or_else(|| game.stack.last())
            .map_or(0, |t| game.power_toughness(t.card).0);
        if p > 0 {
            return Some(p);
        }
    }
    None
}

fn is_cost_phrase(s: &str) -> bool {
    let l = s.trim().to_ascii_lowercase();
    l.starts_with("pay ")
        || l.starts_with("discard ")
        || l.starts_with("sacrifice ")
        || l.starts_with("exile ")
        || l.starts_with("behold ")
        || l.starts_with("blight ")
        || l == "forage"
        || l.starts_with("forage ")
        || l.starts_with("collect evidence ")
        || l.starts_with("tap ")
        || l.starts_with("untap ")
        || l.starts_with("reveal ")
        || l.starts_with("mill ")
        || l.starts_with("waterbend ")
        || l.starts_with("return ")
}

fn cost_def_summary(c: &CostDef) -> String {
    match c {
        CostDef::ManaCost { cost } => format!("pay {cost}"),
        CostDef::PayLifeCost { amount } => format!("pay {amount} life"),
        CostDef::PayLifeSourcePowerCost => "pay life equal to its power".to_string(),
        CostDef::PayEnergyCost { amount } => format!("pay {amount} energy"),
        CostDef::DiscardCardCost { .. } | CostDef::DiscardSourceCost | CostDef::DiscardHandCost => {
            "discard a card".to_string()
        }
        CostDef::SacrificeTargetCost { .. } | CostDef::SacrificeSourceCost => "sacrifice a permanent".to_string(),
        CostDef::ExileFromGraveCost { .. }
        | CostDef::ExileFromHandCost { .. }
        | CostDef::ExileTargetCost { .. }
        | CostDef::ExileSourceCost
        | CostDef::ExileSourceFromGraveCost => "exile a card".to_string(),
        CostDef::TapSourceCost | CostDef::TapTargetCost { .. } => "tap an untapped permanent".to_string(),
        CostDef::UntapTargetCost { .. } => "untap a permanent".to_string(),
        CostDef::CollectEvidenceCost { amount } => format!("collect evidence {amount}"),
        CostDef::ForageCost => "forage".to_string(),
        CostDef::MillCardsCost { amount } => format!("mill {amount} cards"),
        CostDef::ReturnToHandChosenControlledPermanentCost { .. } => "return a permanent to your hand".to_string(),
        _ => "pay the cost".to_string(),
    }
}

fn or_cost_option_payable(game: &Game, seat: Seat, src: ObjId, c: &CostDef) -> bool {
    let me = game.player(seat);
    match c {
        CostDef::PayLifeCost { amount } => me.life >= *amount,
        CostDef::PayLifeSourcePowerCost => me.life >= game.power_toughness(src).0,
        CostDef::DiscardCardCost { filter, amount, .. } => {
            me.hand.iter().filter(|&&cid| game.filter_matches(filter, seat, Some(src), cid)).count() >= *amount
        }
        CostDef::ExileFromGraveCost { amount, filter } => {
            me.graveyard.iter().filter(|&&cid| cid != src && game.filter_matches(filter, seat, Some(src), cid)).count()
                >= *amount
        }
        CostDef::ExileFromHandCost { filter, .. } => {
            me.hand.iter().any(|&cid| game.filter_matches(filter, seat, Some(src), cid))
        }
        CostDef::SacrificeTargetCost { filter, amount }
        | CostDef::TapTargetCost { filter, amount }
        | CostDef::UntapTargetCost { filter, amount }
        | CostDef::ReturnToHandChosenControlledPermanentCost { filter, amount } => {
            game.battlefield
                .iter()
                .filter(|&&bid| game.obj(bid).controller == seat && game.filter_matches(filter, seat, Some(src), bid))
                .count()
                >= *amount
        }
        CostDef::MillCardsCost { amount } => me.library.len() >= *amount,
        _ => true,
    }
}

fn find_active_or_cost(costs: &[CostDef]) -> Option<&[CostDef]> {
    for c in costs {
        if let CostDef::OrCost { costs: inner } = c {
            if inner.len() >= 2 {
                return Some(inner);
            }
        }
    }
    None
}

fn active_or_cost_texts(game: &Game, seat: Seat) -> Option<(String, String)> {
    let item =
        game.unpaid.and_then(|i| game.stack.get(i)).or(game.resolving_item.as_ref()).or_else(|| game.stack.last())?;
    let src = item.card;
    let def = game.item_def(item);
    let found: Option<&[CostDef]> = if let Some((ab_i, _)) = item.ability {
        def.abilities.get(ab_i).and_then(|a| a.activated()).and_then(|(_, _, _, cs, _)| find_active_or_cost(cs))
    } else {
        find_active_or_cost(&def.spell.costs).or_else(|| {
            def.abilities.iter().find_map(|a| match a {
                AbilityDef::EvokeAbility { costs, .. } | AbilityDef::KickerAbility { costs, .. } => {
                    find_active_or_cost(costs)
                }
                AbilityDef::WardAbility { effects, .. } => effects.iter().find_map(|e| match e {
                    playmat_engine::card::EffectDef::CounterUnlessPaysEffect { cost, .. } => find_active_or_cost(cost),
                    _ => None,
                }),
                _ => None,
            })
        })
    };
    let inner = found?;
    let usable: Vec<&CostDef> = inner.iter().filter(|c| or_cost_option_payable(game, seat, src, c)).collect();
    if usable.len() >= 2 {
        Some((cost_def_summary(usable[0]), cost_def_summary(usable[1])))
    } else {
        Some((cost_def_summary(&inner[0]), cost_def_summary(&inner[1])))
    }
}

/// Extracts `(left_text, right_text)` for binary `OrCost` `Query::YesNo` prompts (`Answer::Bool(true)` = `left`,
/// `Answer::Bool(false)` = `right`) across both `HEAD` (`"pay which cost?"`) and formatted `"{First} or {second}?"`
/// prompts using only committed `HEAD` fields of `Game`.
pub fn yes_no_choice_texts(game: &Game, seat: Seat, message: &str) -> Option<(String, String)> {
    let trimmed = message.trim();
    if trimmed.eq_ignore_ascii_case("pay which cost?") {
        return active_or_cost_texts(game, seat);
    }
    let body = trimmed.strip_suffix('?')?;
    if body.to_ascii_lowercase().contains(" to avoid ") {
        return None;
    }
    let (left, right) = body.split_once(" or ")?;
    if is_cost_phrase(left) && is_cost_phrase(right) {
        return Some((left.trim().to_string(), right.trim().to_string()));
    }
    None
}

/// Returns `(true_is_lethal, false_is_lethal)` for a `Query::YesNo` prompt, accounting for both branches of `OrCost`
/// (`Answer::Bool(true)` picks the first cost and `Answer::Bool(false)` picks the second cost).
pub fn yes_no_lethal_sides(game: &Game, seat: Seat, message: &str) -> (bool, bool) {
    let life = game.player(seat).life;
    if let Some((left, right)) = yes_no_choice_texts(game, seat, message) {
        let tl = cost_button_life_payment(game, &left).is_some_and(|n| life <= n);
        let fl = cost_button_life_payment(game, &right).is_some_and(|n| life <= n);
        return (tl, fl);
    }
    let tl = cost_button_life_payment(game, message).is_some_and(|n| life <= n);
    (tl, false)
}

/// Mana yield of a single mana ability (handles `AnyColorManaAbility` storing `[*amount; 5]` across all 5 colors).
#[inline]
pub fn single_mana_yield(a: &AbilityDef) -> u32 {
    match a {
        AbilityDef::AnyColorManaAbility { amount, .. } => *amount,
        AbilityDef::ActivateIfConditionAnyColorManaAbility { .. }
        | AbilityDef::NykthosShrineToNyxManaAbility { .. } => 1,
        other => other.mana().map_or(0, |m| m.colored.iter().copied().max().unwrap_or(0) + m.colorless),
    }
}

/// Total usable mana available to `seat` right now (floating mana + untapped permanents, respecting summoning sickness
/// on mana dorks and multi-mana lands/rocks such as Lotus Field or Gilded Lotus).
pub fn usable_mana_total(game: &Game, seat: Seat) -> u32 {
    let untapped: u32 = game
        .battlefield
        .iter()
        .filter_map(|id| {
            let o = game.obj(*id);
            if o.controller != seat || o.tapped {
                return None;
            }
            if game.has_type(*id, CardType::Creature) && o.sick && !game.has_ability(*id, &AbilityDef::HasteAbility) {
                return None;
            }
            let y = o.def.abilities.iter().map(single_mana_yield).max().unwrap_or(0);
            (y > 0).then_some(y)
        })
        .sum();
    untapped + game.player(seat).mana_pool.total()
}

/// If `message` is a Phyrexian life-replacement prompt ("Pay 2 life instead of {W}?"), return the WUBRG index (0..5).
fn phyrexian_color_index(message: &str) -> Option<usize> {
    let rest = message.trim_start().strip_prefix("Pay 2 life instead of {")?;
    match rest.as_bytes().first()? {
        b'W' => Some(0),
        b'U' => Some(1),
        b'B' => Some(2),
        b'R' => Some(3),
        b'G' => Some(4),
        _ => None,
    }
}

fn can_pay_color_without_life(game: &Game, seat: Seat, color: usize) -> bool {
    if game.player(seat).mana_pool.colored[color] > 0 {
        return true;
    }
    game.battlefield.iter().any(|id| {
        let o = game.obj(*id);
        o.controller == seat
            && !o.tapped
            && (!game.has_type(*id, CardType::Creature) || !o.sick || game.has_ability(*id, &AbilityDef::HasteAbility))
            && o.def.abilities.iter().any(|a| a.mana().is_some_and(|m| m.colored[color] > 0))
    })
}

/// Whether the AI should decline a yes/no prompt in the current game state: replicate (always) or any lethal life
/// payment on the `true` branch when `false` is non-lethal (#419).
pub fn declines_in_game(game: &Game, seat: Seat, message: &str) -> bool {
    if declines(message) {
        return true;
    }
    let (tl, fl) = yes_no_lethal_sides(game, seat, message);
    tl && !fl
}

fn progress(game: &Game, seat: Seat) -> Progress {
    let p = game.player(seat);
    let tapped = game.battlefield.iter().filter(|id| game.obj(**id).tapped).count() as u64;
    Progress([
        game.turn as u64,
        game.step.map(|s| s as u64).unwrap_or(99),
        game.stack.len() as u64,
        game.battlefield.len() as u64,
        p.hand.len() as u64,
        p.graveyard.len() as u64,
        p.mana_pool.total() as u64,
        tapped,
        (p.life as i64 + 1000) as u64 * 1000 + (game.player(game.opponent(seat)).life as i64 + 1000) as u64,
    ])
}

impl Policy {
    /// The quick answers of a `Config::playout` version (1, or 2 for the stronger ones)
    pub fn version(v: u8) -> Policy {
        Policy { v2: v >= 2, ..Policy::default() }
    }

    /// The quick answers of a `Config::playout` version guided by an optional Playbook
    pub fn with_playbook(v: u8, playbook: Option<Arc<crate::playbook::Playbook>>) -> Policy {
        Policy { v2: v >= 2, playbook, ..Policy::default() }
    }

    pub fn answer(&mut self, game: &Game, seat: Seat, q: &Query) -> Answer {
        match q {
            Query::Priority { playable } => {
                self.tried_blockers.clear();
                let playable = self.playable(game, seat, playable);
                let a = self.priority(game, seat, &playable);
                self.played(&a);
                a
            }
            Query::PlayMana { cost, sources } => pay(game, seat, cost, sources),
            Query::Target { players, objs, required } => self.target(game, seat, players, objs, *required),
            Query::Attackers { creatures } => attack_with(game, seat, creatures, self.playbook.as_deref()),
            Query::Blockers { creatures } => self.block(game, seat, creatures),
            Query::BlockTarget { attackers } => self.block_target(game, attackers),
            Query::Cards { objs, required } => cards_with(game, seat, objs, *required, self.playbook.as_deref()),
            Query::MultiAmount { defaults, .. } => {
                Answer::Text(defaults.iter().map(|d| d.to_string()).collect::<Vec<_>>().join(" "))
            }
            Query::ChooseAbility { source, abilities } if self.v2 => loyalty_ability(game, seat, *source, abilities)
                .or_else(|| {
                    prefer_non_mana_ability(game, seat, *source, abilities).map(|i| Answer::Ability(*source, i))
                })
                .unwrap_or_else(|| choose_ability(game, seat, *source, abilities)),
            Query::ChooseAbility { source, abilities } => prefer_non_mana_ability(game, seat, *source, abilities)
                .map(|i| Answer::Ability(*source, i))
                .unwrap_or_else(|| choose_ability(game, seat, *source, abilities)),
            Query::PickTrigger { .. } => Answer::Trigger(0),
            Query::YesNo { message } => {
                let (tl, fl) = yes_no_lethal_sides(game, seat, message);
                if fl && !tl {
                    return Answer::Bool(true);
                }
                let decline = declines(message)
                    || (tl && !fl)
                    || phyrexian_color_index(message)
                        .is_some_and(|color| can_pay_color_without_life(game, seat, color));
                Answer::Bool(!decline)
            }
            Query::ChooseMode { modes } => self.choose_mode(game, seat, modes),
            Query::Amount { min, max } => Answer::Int(x_amount(game, seat).clamp(*min, (*max).max(*min))),
            Query::Choice { message, choices } => choice(game, seat, message, choices),
        }
    }

    fn choose_mode(&self, game: &Game, seat: Seat, modes: &[usize]) -> Answer {
        if let (Some(pb), Some(top)) = (self.playbook.as_deref(), game.stack.last()) {
            let name = game.obj(top.card).def.name.as_str();
            if let Some(m) = pb.preferred_mode(name, game, seat, modes) {
                return Answer::Mode(m);
            }
        }
        modes.first().map(|m| Answer::Mode(*m)).unwrap_or(Answer::ModeDone)
    }

    /// The playable objects less those that came straight back last time. Call once per priority question.
    pub fn playable(&mut self, game: &Game, seat: Seat, playable: &[ObjId]) -> Vec<ObjId> {
        let now = progress(game, seat);
        match self.last.take() {
            Some((before, Some(played))) if before == now => self.banned.push(played),
            Some((before, _)) if before == now => {}
            _ => self.banned.clear(),
        }
        self.last = Some((now, None));
        playable.iter().copied().filter(|id| !self.banned.contains(id)).collect()
    }

    /// What was answered at the priority question `playable` was called for.
    pub fn played(&mut self, a: &Answer) {
        if let Some((_, played)) = self.last.as_mut() {
            *played = match a {
                Answer::Obj(id) | Answer::Ability(id, _) => Some(*id),
                _ => None,
            };
        }
    }

    /// A land first, then the costliest spell in hand, in a main phase of the seat's own turn with nothing on the
    /// stack; otherwise pass. Abilities of permanents are left to the search.
    pub fn priority(&mut self, game: &Game, seat: Seat, playable: &[ObjId]) -> Answer {
        if self.v2 {
            return self.priority_v2(game, seat, playable);
        }
        let main = game.step.is_some_and(|s| s.is_main());
        if game.active != Some(seat) || !main || !game.stack.is_empty() {
            return Answer::Bool(false);
        }
        let in_hand: Vec<ObjId> = playable.iter().copied().filter(|id| game.obj(*id).zone == Zone::Hand).collect();
        if let Some(land) = in_hand.iter().find(|id| game.obj(**id).def.types.contains(&CardType::Land)) {
            return Answer::Obj(*land);
        }
        if let Some(vapors) = opponent_creature_hate_to_destroy(game, seat, playable) {
            return Answer::Obj(vapors);
        }
        let has_creature_hate = has_opponent_creature_entry_destroy(game, seat);
        in_hand
            .iter()
            .chain(
                playable
                    .iter()
                    .filter(|id| matches!(game.obj(**id).zone, Zone::Command | Zone::Graveyard | Zone::Exile)),
            )
            .filter(|id| !has_creature_hate || !game.obj(**id).def.types.contains(&CardType::Creature))
            .max_by_key(|id| game.obj(**id).def.mana_value())
            .map(|id| Answer::Obj(*id))
            .unwrap_or(Answer::Bool(false))
    }

    /// Whether what is being cast or put on the stack (the top) hurts its targets.
    fn harmful(&mut self, game: &Game) -> bool {
        let Some(top) = game.stack.last() else { return true };
        let key = (top.card.0 as usize, top.ability.map(|(i, _)| i));
        if let Some(h) = self.harmful.get(&key) {
            return *h;
        }
        let def = game.item_def(top);
        let text = match top.ability {
            Some((i, _)) => def
                .abilities
                .get(i)
                .map(|a| {
                    if let Some((rule, effects, ..)) = a.activated() {
                        let after = rule.split_once(':').map_or(rule, |(_, r)| r);
                        format!("{} {effects:?}", after.to_lowercase()).to_lowercase()
                    } else {
                        format!("{a:?}").to_lowercase()
                    }
                })
                .unwrap_or_default(),
            None => format!("{} {:?}", def.spell.rule, def.spell.effects).to_lowercase(),
        };
        let h = HARMFUL.iter().any(|w| text.contains(w))
            || [
                "destroy",
                "exile",
                "damage",
                "bounce",
                "tap",
                "counterunless",
                "sacrifice",
                "fight",
                "loselife",
                "putintolibrary",
                "shuffleintolibrary",
                "gaincontroltarget",
                "chaoswarp",
            ]
            .iter()
            .any(|w| text.contains(w));
        self.harmful.insert(key, h);
        h
    }

    fn target(&mut self, game: &Game, seat: Seat, players: &[Seat], objs: &[ObjId], required: bool) -> Answer {
        // nothing left to choose ("up to one" with no legal target): done
        if players.is_empty() && objs.is_empty() {
            return Answer::Bool(false);
        }
        // Optional proliferate choice: only add counters that help us or hurt opponents, then stop.
        if !required && is_proliferating(game) {
            let best_obj = objs
                .iter()
                .copied()
                .map(|id| (id, proliferate_score(game, seat, Target::Obj(id))))
                .filter(|(_, sc)| *sc > 0)
                .max_by_key(|(_, sc)| *sc);
            let best_player = players
                .iter()
                .copied()
                .map(|p| (p, proliferate_score(game, seat, Target::Player(p))))
                .filter(|(_, sc)| *sc > 0)
                .max_by_key(|(_, sc)| *sc);
            return match (best_obj, best_player) {
                (Some((id, os)), Some((p, ps))) => {
                    if ps > os {
                        Answer::Player(p)
                    } else {
                        Answer::Obj(id)
                    }
                }
                (Some((id, _)), None) => Answer::Obj(id),
                (None, Some((p, _))) => Answer::Player(p),
                (None, None) => Answer::Bool(false),
            };
        }
        // Choosing which opponent (or planeswalker) a declared attacker attacks in multiplayer.
        if game.step == Some(Step::DeclareAttackers) && game.stack.is_empty() && !players.is_empty() {
            if let Some(p) = best_attack_target(game, seat, players) {
                return Answer::Player(p);
            }
        }
        let harmful = self.harmful(game);
        if self.v2 {
            if let Some(a) = self.target_v2(game, seat, players, objs, harmful) {
                return a;
            }
        }
        let value = |id: &ObjId| {
            let o = game.obj(*id);
            if o.zone == Zone::Battlefield {
                eval::permanent_score(game, *id)
            } else {
                eval::hand_card_score(game, *id)
            }
        };
        let whose = |id: &ObjId| game.obj(*id).controller;
        let opp_players: Vec<Seat> = players.iter().copied().filter(|&p| !game.is_ally(seat, p)).collect();
        if harmful {
            if let Some(best) = objs.iter().filter(|o| !game.is_ally(seat, whose(o))).max_by_key(|o| value(o)) {
                return Answer::Obj(*best);
            }
            if let Some(opp) = best_attack_target(game, seat, &opp_players).or_else(|| opp_players.first().copied()) {
                return Answer::Player(opp);
            }
            if !required {
                return Answer::Bool(false);
            }
        } else {
            if let Some(best) = objs.iter().filter(|o| whose(o) == seat).max_by_key(|o| value(o)) {
                return Answer::Obj(*best);
            }
            if let Some(best) = objs.iter().filter(|o| game.is_ally(seat, whose(o))).max_by_key(|o| value(o)) {
                return Answer::Obj(*best);
            }
            if players.contains(&seat) {
                return Answer::Player(seat);
            }
            if let Some(&ally) = players.iter().find(|&&p| game.is_ally(seat, p)) {
                return Answer::Player(ally);
            }
            if !required {
                return Answer::Bool(false);
            }
        }
        // only the wrong side (the AI picks whenever it can: a done means different things to Java's dialogs): the least the choice costs
        if harmful {
            objs.iter().min_by_key(|o| value(o)).map(|o| Answer::Obj(*o))
        } else {
            objs.iter()
                .max_by_key(|o| if game.is_ally(seat, whose(o)) { value(o) } else { -value(o) })
                .map(|o| Answer::Obj(*o))
        }
        .or_else(|| players.first().map(|p| Answer::Player(*p)))
        .unwrap_or(Answer::Stop)
    }

    /// Blocks that kill the attacker or survive it, and chump/gang-blocks (including tramplers) when the attack is
    /// lethal (or below playbook threshold).
    fn block(&mut self, game: &Game, seat: Seat, creatures: &[ObjId]) -> Answer {
        let attackers = rules::attackers(game);
        let unblocked: Vec<ObjId> = attackers.iter().copied().filter(|a| !game.obj(*a).blocked).collect();
        let incoming: i32 = attackers.iter().map(|a| incoming_player_damage(game, *a)).sum();
        let life = game.player(seat).life;
        let chump_at = self.playbook.as_deref().map_or(0, |pb| pb.chump_block_life_threshold);
        let lethal = incoming >= life || (chump_at > 0 && life - incoming <= chump_at && incoming >= 4);
        let available: Vec<ObjId> = creatures
            .iter()
            .copied()
            .filter(|b| !self.tried_blockers.contains(b) && game.obj(*b).blocking.is_empty())
            .collect();

        let true_lethal = incoming >= life;
        for b in &available {
            let (bp, bt) = game.power_toughness(*b);
            let b_deathtouch = game.has_ability(*b, &AbilityDef::DeathtouchAbility);
            let protected = self.playbook.as_deref().is_some_and(|pb| pb.is_protected(&game.obj(*b).def.name));
            let max_prev = if true_lethal {
                attackers
                    .iter()
                    .copied()
                    .filter(|a| rules::can_block(game, *b, *a))
                    .map(|a| damage_prevented(game, *b, a))
                    .max()
                    .unwrap_or(0)
            } else {
                0
            };
            let good = unblocked.iter().copied().filter(|a| rules::can_block(game, *b, *a)).find(|a| {
                if true_lethal {
                    let prev = damage_prevented(game, *b, *a);
                    // Never waste a blocker on a small "good trade" while dying to a bigger unblocked attacker.
                    if incoming - prev >= life && prev < max_prev {
                        return false;
                    }
                }
                let (ap, at) = game.power_toughness(*a);
                let a_deathtouch = game.has_ability(*a, &AbilityDef::DeathtouchAbility);
                let survives = bt > ap && !(a_deathtouch && ap > 0);
                if protected && !survives {
                    return false;
                }
                let kills = bp >= at || (b_deathtouch && bp > 0);
                survives || (kills && eval::permanent_score(game, *a) >= eval::permanent_score(game, *b))
            });
            if let Some(a) = good {
                self.tried_blockers.push(*b);
                self.blocker = Some(a);
                return Answer::Obj(*b);
            }
        }

        if lethal {
            // Sac cheapest available blocker first (e.g. tokens before real creatures) to stop lethal / trample overflow
            let mut chumpers: Vec<ObjId> = available
                .iter()
                .copied()
                .filter(|b| {
                    let protected = self.playbook.as_deref().is_some_and(|pb| pb.is_protected(&game.obj(*b).def.name));
                    !protected || incoming >= life
                })
                .collect();
            chumpers.sort_by_key(|b| eval::permanent_score(game, *b));
            for b in chumpers {
                let target = attackers
                    .iter()
                    .copied()
                    .filter(|a| rules::can_block(game, b, *a) && damage_prevented(game, b, *a) > 0)
                    .max_by_key(|a| (damage_prevented(game, b, *a), incoming_player_damage(game, *a)));
                if let Some(a) = target {
                    self.tried_blockers.push(b);
                    self.blocker = Some(a);
                    return Answer::Obj(b);
                }
            }
        }

        Answer::Bool(true)
    }

    fn block_target(&mut self, game: &Game, attackers: &[ObjId]) -> Answer {
        match self.blocker.take() {
            Some(a) if attackers.contains(&a) => Answer::Obj(a),
            _ => attackers
                .iter()
                .max_by_key(|a| (incoming_player_damage(game, **a), game.power_toughness(**a).0))
                .map(|a| Answer::Obj(*a))
                .unwrap_or(Answer::Bool(false)),
        }
    }
}

/// Combat damage this attacker is still projected to deal to the defending player given currently declared blockers,
/// accounting for trample overflow, double strike, and attacker deathtouch.
pub(crate) fn incoming_player_damage(game: &Game, attacker: ObjId) -> i32 {
    let o = game.obj(attacker);
    if o.attacking_pw.is_some() {
        return 0;
    }
    let ap = game.power_toughness(attacker).0.max(0);
    let total = if game.has_ability(attacker, &AbilityDef::DoubleStrikeAbility) { ap * 2 } else { ap };
    if !o.blocked {
        return total;
    }
    if !game.has_ability(attacker, &AbilityDef::TrampleAbility) {
        return 0;
    }
    let deathtouch = game.has_ability(attacker, &AbilityDef::DeathtouchAbility);
    let absorbed: i32 =
        o.blocked_by.iter().map(|b| if deathtouch { 1 } else { game.power_toughness(*b).1.max(0) }).sum();
    (total - absorbed).max(0)
}

/// How much projected player damage adding `blocker` to `attacker` would prevent.
pub(crate) fn damage_prevented(game: &Game, blocker: ObjId, attacker: ObjId) -> i32 {
    let rem = incoming_player_damage(game, attacker);
    if rem <= 0 {
        return 0;
    }
    if !game.has_ability(attacker, &AbilityDef::TrampleAbility) {
        return rem;
    }
    let absorb = if game.has_ability(attacker, &AbilityDef::DeathtouchAbility) {
        1
    } else {
        game.power_toughness(blocker).1.max(0)
    };
    rem.min(absorb)
}

/// Attacks with creatures guided by combat heuristics and optional Playbook role protection + aggression.
fn attack_with(game: &Game, seat: Seat, creatures: &[ObjId], pb: Option<&crate::playbook::Playbook>) -> Answer {
    let opps = living_opponents(game, seat);
    let opp = best_attack_target(game, seat, &opps).unwrap_or_else(|| game.opponent(seat));
    let blockers: Vec<ObjId> = game
        .battlefield
        .iter()
        .copied()
        .filter(|b| {
            let o = game.obj(*b);
            o.controller == opp && !o.tapped && game.has_type(*b, CardType::Creature)
        })
        .collect();
    let mut atk_powers: Vec<i32> =
        creatures.iter().chain(rules::attackers(game).iter()).map(|c| game.power_toughness(*c).0.max(0)).collect();
    let power: i32 = atk_powers.iter().sum();
    atk_powers.sort_unstable_by(|a, b| b.cmp(a));
    // Guaranteed unblocked damage even if opponent blocks the largest attackers (ignoring flying/evasion, conservative).
    let unblocked_min: i32 = atk_powers.iter().skip(blockers.len()).sum();
    let hand_pump: i32 = if atk_powers.len() > blockers.len() {
        let avail_mana = crate::playbook::available_mana(game, seat);
        game.player(seat)
            .hand
            .iter()
            .filter_map(|id| {
                let def = &game.obj(*id).def;
                let k = spell_kind(def);
                if !def.types.contains(&CardType::Instant) || !k.pump || def.mana_value() > avail_mana {
                    return None;
                }
                let colors_ok = def
                    .cost
                    .colored
                    .iter()
                    .enumerate()
                    .all(|(ci, &need)| need == 0 || can_pay_color_without_life(game, seat, ci));
                colors_ok.then_some(k.pump_power.unwrap_or(2))
            })
            .max()
            .unwrap_or(0)
    } else {
        0
    };
    let lethal = power >= game.player(opp).life + blockers.len() as i32 * 2
        || (unblocked_min > 0 && unblocked_min + hand_pump >= game.player(opp).life);
    let pos_attackers: Vec<ObjId> = creatures.iter().copied().filter(|c| game.power_toughness(*c).0 > 0).collect();
    let swarm_advantage =
        pos_attackers.len() >= blockers.len() + 2 || (pos_attackers.len() > blockers.len() && unblocked_min >= 4);
    if blockers.is_empty() && !creatures.is_empty() {
        // Even with no blockers, control/ramp/combo decks keep protected mana dorks back unless lethal or they deal >= 2
        if pb.is_some_and(|p| p.aggression < 0) && !lethal {
            for c in creatures {
                let (cp, _) = game.power_toughness(*c);
                if cp <= 0 {
                    continue;
                }
                if pb.is_some_and(|p| p.has_role(&game.obj(*c).def.name, "mana_dork")) && cp <= 1 {
                    continue;
                }
                return Answer::Obj(*c);
            }
            return Answer::Bool(true);
        }
        return Answer::Text("special".into());
    }
    if lethal && !creatures.is_empty() {
        return Answer::Text("special".into());
    }
    let aggro = pb.map_or(0, |p| p.aggression);
    for c in creatures {
        let (cp, ct) = game.power_toughness(*c);
        if cp <= 0 {
            continue;
        }
        let name = game.obj(*c).def.name.as_str();
        let protected = pb.is_some_and(|p| p.is_protected(name));
        let dies = blockers.iter().any(|b| rules::can_block(game, *b, *c) && game.power_toughness(*b).0 >= ct);
        if !dies {
            // Protected utility creatures (e.g. mana dorks) still don't swing into bad taps when defensive
            if protected && aggro < 0 && cp <= 1 {
                continue;
            }
            return Answer::Obj(*c);
        }
        // Aggressive playbooks happily trade non-protected attackers into equal or smaller blockers
        if !protected && aggro >= 40 {
            let trades_up_or_even = blockers
                .iter()
                .filter(|b| rules::can_block(game, **b, *c) && game.power_toughness(**b).0 >= ct)
                .all(|b| cp >= game.power_toughness(*b).1);
            if trades_up_or_even {
                return Answer::Obj(*c);
            }
        }
    }
    // Go-wide swarm: when we clearly outnumber the opponent's blockers, attack with the swarm instead of sitting back.
    if swarm_advantage {
        let has_protected_dork = pb
            .is_some_and(|p| p.aggression < 0 && pos_attackers.iter().any(|c| p.is_protected(&game.obj(*c).def.name)));
        if !has_protected_dork {
            return Answer::Text("special".into());
        }
        if let Some(c) =
            pos_attackers.iter().copied().find(|c| !pb.is_some_and(|p| p.is_protected(&game.obj(*c).def.name)))
        {
            return Answer::Obj(c);
        }
    }
    Answer::Bool(true)
}

/// A mana source that makes a color still owed, else any; Cancel when none helps.
fn pay(game: &Game, seat: Seat, cost: &str, sources: &[ObjId]) -> Answer {
    let owed = ManaCost::parse(cost).unwrap_or_default();
    let makes = |id: &ObjId| -> [u32; 6] {
        let mut m = [0u32; 6];
        for a in game.obj(*id).def.abilities.iter() {
            if let Some(mana) = a.mana() {
                for (k, n) in mana.colored.iter().enumerate() {
                    m[k] += n;
                }
                m[5] += mana.colorless;
            }
        }
        m
    };
    let mut mine: Vec<ObjId> = sources.iter().copied().filter(|s| game.obj(*s).controller == seat).collect();
    // the permanent whose ability this pays for doesn't tap for it while another source can (Mutavault animated
    // and then tapped for its own {1} can't attack)
    if let Some(top) = game.stack.last().filter(|t| t.ability.is_some()) {
        if mine.len() > 1 {
            mine.retain(|s| *s != top.card);
        }
    }
    // a color owed: the source making the fewest other colors, so flexible lands stay for later
    for (k, n) in owed.colored.iter().enumerate() {
        if *n > 0 {
            if let Some(s) =
                mine.iter().filter(|s| makes(s)[k] > 0).min_by_key(|s| makes(s).iter().filter(|n| **n > 0).count())
            {
                return Answer::Obj(*s);
            }
        }
    }
    if owed.colorless > 0 {
        if let Some(s) = mine.iter().find(|s| makes(s)[5] > 0) {
            return Answer::Obj(*s);
        }
    }
    if owed.snow > 0 {
        // a snow symbol: only a snow permanent's mana pays it
        if let Some(s) = mine.iter().find(|s| game.is_snow(**s)) {
            return Answer::Obj(*s);
        }
    }
    if owed.generic > 0 || owed.x > 0 {
        // generic: the least useful source (colorless first, then the fewest colors)
        if let Some(s) = mine.iter().min_by_key(|s| {
            let m = makes(s);
            // lands that can become creatures pay last, after creatures
            let animates = game
                .obj(**s)
                .def
                .abilities
                .iter()
                .enumerate()
                .any(|(i, _)| ability_kind(&game.obj(**s).def, i).animate);
            (
                animates as usize,
                m[..5].iter().filter(|n| **n > 0).count(),
                game.has_type(**s, CardType::Creature) as usize,
            )
        }) {
            return Answer::Obj(*s);
        }
    }
    Answer::Bool(false)
}

/// Of a permanent's abilities: for mana, one making a color the spell being paid for needs.
fn choose_ability(game: &Game, _seat: Seat, source: ObjId, abilities: &[usize]) -> Answer {
    let def = &game.obj(source).def;
    let need = game.stack.last().map(|t| game.item_def(t).cost.colored).unwrap_or_default();
    let best = abilities.iter().copied().find(|i| {
        def.abilities.get(*i).and_then(|a| a.mana()).is_some_and(|m| (0..5).any(|k| m.colored[k] > 0 && need[k] > 0))
    });
    Answer::Ability(source, best.or(abilities.first().copied()).unwrap_or(0))
}

fn prefer_non_mana_ability(game: &Game, seat: Seat, source: ObjId, abilities: &[usize]) -> Option<usize> {
    if game.unpaid.is_some() || game.mana_paid.is_some() {
        return None;
    }
    let o = game.obj(source);
    let def = &o.def;
    // Adventurer / Omen picker (`a0` = Adventure/Omen spell, `a1` = main creature): for Omen cards (such as Twinmaw
    // Stormbrood, whose Omen shuffles the Dragon back into the library!) or free/alt casts, prefer `1` (the creature)
    // whenever `1` is offered and payable, unless at critical life needing an Omen removal spell immediately.
    if let Some(adv) = def.adventure.as_ref() {
        if abilities.contains(&1) {
            let can_afford_main =
                o.play_free || o.play_cost.is_some() || usable_mana_total(game, seat) >= def.mana_value();
            if !can_afford_main && abilities.contains(&0) {
                return Some(0);
            }
            if can_afford_main && (adv.omen || o.play_free || o.play_cost.is_some()) {
                let opp = game.opponent(seat);
                let ak = spell_kind(adv);
                let opp_has_creatures = game
                    .battlefield
                    .iter()
                    .any(|id| game.obj(*id).controller == opp && game.has_type(*id, CardType::Creature));
                let emergency_omen =
                    adv.omen && game.player(seat).life <= 6 && (ak.removal || ak.damage.is_some()) && opp_has_creatures;
                if !emergency_omen {
                    return Some(1);
                }
            }
        }
    }
    abilities.iter().copied().find(|i| def.abilities.get(*i).is_some_and(|a| a.mana().is_none()))
}

#[inline]
pub fn creature_crew_power(game: &Game, id: ObjId, saddle: bool) -> i32 {
    let (p, t) = game.power_toughness(id);
    if game.has_ability(id, &AbilityDef::CrewSaddleWithToughnessAbility)
        || (!saddle && game.has_ability(id, &AbilityDef::CrewWithToughnessAbility))
    {
        t
    } else if game.has_ability(id, &AbilityDef::CrewSaddleIncreasedPowerAbility)
        || (!saddle && game.has_ability(id, &AbilityDef::CrewIncreasedPowerAbility))
    {
        p + 2
    } else {
        p
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ActiveCrewState {
    pub source: ObjId,
    pub saddle: bool,
    pub need: i32,
    pub selected_power: i32,
}

fn find_crew_or_saddle_cost(costs: &[CostDef]) -> Option<(i32, bool)> {
    for c in costs {
        match c {
            CostDef::CrewCost { value } => return Some((*value, false)),
            CostDef::SaddleCost { value } => return Some((*value, true)),
            CostDef::OrCost { costs: inner } => {
                if let Some(found) = find_crew_or_saddle_cost(inner) {
                    return Some(found);
                }
            }
            _ => {}
        }
    }
    None
}

pub fn active_crew_state_slices(game: &Game, seat: Seat, objs: &[ObjId], required: bool) -> Option<ActiveCrewState> {
    if required {
        return None;
    }
    let unpaid_idx = game.unpaid?;
    if game.mana_paid != Some(unpaid_idx) {
        return None;
    }
    let item = game.stack.get(unpaid_idx)?;
    if item.controller != seat {
        return None;
    }
    let def = game.item_def(item);
    let (need, saddle) = if let Some((ab_i, _)) = item.ability {
        let (_, _, _, costs, _) = def.abilities.get(ab_i)?.activated()?;
        find_crew_or_saddle_cost(costs)?
    } else {
        find_crew_or_saddle_cost(&def.spell.costs).or_else(|| {
            if item.kicked {
                def.abilities.iter().find_map(|a| match a {
                    AbilityDef::TeamworkAbility { n, .. } => Some((*n, false)),
                    _ => None,
                })
            } else {
                None
            }
        })?
    };
    if !objs.iter().all(|&o| {
        o != item.card
            && (o.0 as usize) < game.objs.len()
            && game.obj(o).zone == Zone::Battlefield
            && game.obj(o).controller == seat
    }) {
        return None;
    }
    let selected_power: i32 = game
        .battlefield
        .iter()
        .copied()
        .filter(|&c| {
            c != item.card
                && game.obj(c).controller == seat
                && !game.obj(c).tapped
                && game.has_type(c, CardType::Creature)
                && !objs.contains(&c)
        })
        .map(|c| creature_crew_power(game, c, saddle))
        .sum();
    Some(ActiveCrewState { source: item.card, saddle, need, selected_power })
}

#[inline]
pub fn active_crew_state(game: &Game, seat: Seat, q: &Query) -> Option<ActiveCrewState> {
    match q {
        Query::Cards { objs, required } => active_crew_state_slices(game, seat, objs, *required),
        _ => None,
    }
}

#[inline]
pub fn vehicle_crew_need(def: &playmat_engine::card::CardDef) -> Option<i32> {
    def.abilities
        .iter()
        .filter_map(|a| a.activated())
        .flat_map(|(_, _, _, costs, _)| costs.iter())
        .filter_map(|c| match c {
            CostDef::CrewCost { value } => Some(*value),
            _ => None,
        })
        .min()
}

fn profitable_vehicle_to_crew(game: &Game, seat: Seat, own: &[ObjId]) -> Option<ObjId> {
    let mut sick_pow = 0i32;
    let mut healthy_pows: Vec<i32> = Vec::new();
    for &cid in game.battlefield.iter() {
        let co = game.obj(cid);
        if co.controller != seat || co.tapped || !game.has_type(cid, CardType::Creature) {
            continue;
        }
        let cp = creature_crew_power(game, cid, false);
        if cp <= 0 {
            continue;
        }
        if co.sick && !game.has_ability(cid, &AbilityDef::HasteAbility) {
            sick_pow += cp;
        } else {
            healthy_pows.push(cp);
        }
    }
    healthy_pows.sort_unstable();
    let healthy_sum: i32 = healthy_pows.iter().sum();

    let mut best: Option<(i32, ObjId)> = None;
    for &id in own {
        let o = game.obj(id);
        if o.zone != Zone::Battlefield
            || o.tapped
            || game.has_type(id, CardType::Creature)
            || !game.has_subtype(id, "Vehicle")
        {
            continue;
        }
        if o.sick && !game.has_ability(id, &AbilityDef::HasteAbility) {
            continue;
        }
        let Some(need) = vehicle_crew_need(&o.def) else { continue };
        if sick_pow + healthy_sum < need {
            continue;
        }
        let rem = (need - sick_pow).max(0);
        let tapped_healthy = if rem == 0 {
            0
        } else if let Some(&single) = healthy_pows.iter().find(|&&p| p >= rem) {
            single
        } else {
            let mut acc = 0i32;
            for &p in healthy_pows.iter().rev() {
                acc += p;
                if acc >= rem {
                    break;
                }
            }
            acc
        };
        let (veh_p, _) = game.power_toughness(id);
        if veh_p > 0 && (veh_p >= tapped_healthy || veh_p >= need) {
            let net_gain = veh_p * 2 - tapped_healthy;
            if best.is_none_or(|(b, _)| net_gain > b) {
                best = Some((net_gain, id));
            }
        }
    }
    best.map(|(_, id)| id)
}

/// Cards from the seat's own hand go least valuable first (discards), respecting Playbook discard roles (e.g.
/// discarding Reanimator targets first!); crew/saddle prompts stop immediately once `selected_power >= need` and prefer
/// summoning-sick or minimum-sufficient creatures; library/other cards respect tutor priority or go most valuable first.
fn cards_with(
    game: &Game,
    seat: Seat,
    objs: &[ObjId],
    required: bool,
    pb: Option<&crate::playbook::Playbook>,
) -> Answer {
    if let Some(crew) = active_crew_state_slices(game, seat, objs, required) {
        if crew.selected_power >= crew.need || objs.is_empty() {
            return Answer::Bool(false);
        }
        let rem = (crew.need - crew.selected_power).max(1);
        let pick = objs.iter().copied().filter(|&o| creature_crew_power(game, o, crew.saddle) > 0).min_by_key(|&o| {
            let p = creature_crew_power(game, o, crew.saddle);
            let sick = game.obj(o).sick && !game.has_ability(o, &AbilityDef::HasteAbility);
            let tier = if p >= rem { (0, p) } else { (1, -p) };
            (!sick, tier, eval::permanent_score(game, o))
        });
        if let Some(o) = pick {
            return Answer::Obj(o);
        }
        return Answer::Bool(false);
    }
    let own_hand = objs.iter().all(|o| game.obj(*o).zone == Zone::Hand && game.obj(*o).owner == seat);
    if !required && own_hand {
        return Answer::Bool(false);
    }
    if own_hand {
        if let Some(pb) = pb {
            if !pb.discard_roles_first.is_empty() {
                if let Some(target) =
                    objs.iter().find(|o| pb.has_any_role(&game.obj(**o).def.name, &pb.discard_roles_first))
                {
                    return Answer::Obj(*target);
                }
            }
            let pick = objs.iter().min_by_key(|o| {
                let name = game.obj(**o).def.name.as_str();
                let keep_penalty = if pb.has_any_role(name, &pb.never_discard_roles) { 10_000 } else { 0 };
                eval::hand_card_score(game, **o) + keep_penalty
            });
            return pick.map(|o| Answer::Obj(*o)).unwrap_or(Answer::Bool(false));
        }
        let pick = objs.iter().min_by_key(|o| eval::hand_card_score(game, **o));
        return pick.map(|o| Answer::Obj(*o)).unwrap_or(Answer::Bool(false));
    }
    // Tutor / library search priority from active spell's CardRule
    if let (Some(pb), Some(top)) = (pb, game.stack.last()) {
        if let Some(rule) = pb.rule(&game.obj(top.card).def.name) {
            for want in &rule.tutor_priority {
                if let Some(o) = objs.iter().find(|id| game.obj(**id).def.name == *want) {
                    return Answer::Obj(*o);
                }
            }
        }
    }
    let pick = objs.iter().max_by_key(|o| {
        let v = if game.obj(**o).zone == Zone::Battlefield {
            eval::permanent_score(game, **o)
        } else {
            eval::hand_card_score(game, **o)
        };
        if game.obj(**o).controller == seat {
            v
        } else {
            -v
        }
    });
    pick.map(|o| Answer::Obj(*o)).unwrap_or(Answer::Bool(false))
}

/// X: what the seat's untapped mana sources make beyond the rest of the spell's cost.
pub fn max_x_amount(game: &Game, seat: Seat) -> i32 {
    x_amount(game, seat)
}

fn x_amount(game: &Game, seat: Seat) -> i32 {
    let sources = usable_mana_total(game, seat) as i32;
    let rest = game
        .stack
        .last()
        .map(|t| game.item_def(t).cost.clone())
        .map(|c| (c.generic + c.colorless + c.colored.iter().sum::<u32>()) as i32)
        .unwrap_or(0);
    let per = game.stack.last().map(|t| game.item_def(t).cost.x.max(1) as i32).unwrap_or(1);
    ((sources - rest) / per).max(0)
}

fn choice(game: &Game, seat: Seat, message: &str, choices: &[String]) -> Answer {
    if !choices.is_empty() {
        // a color of mana: one the spell being paid for needs
        let need = game.stack.last().map(|t| game.item_def(t).cost.colored).unwrap_or_default();
        let names = ["White", "Blue", "Black", "Red", "Green"];
        for (k, n) in names.iter().enumerate() {
            if need[k] > 0 {
                if let Some(c) = choices.iter().find(|c| c.eq_ignore_ascii_case(n)) {
                    return Answer::Text(c.clone());
                }
            }
        }
        return Answer::Text(choices[0].clone());
    }
    if message.contains("creature type") {
        // the type most of the seat's creatures share
        let mut counts: HashMap<&str, usize> = HashMap::new();
        for o in game.objs.iter().filter(|o| o.owner == seat && o.def.types.contains(&CardType::Creature)) {
            for s in o.def.subtypes.iter() {
                *counts.entry(s.as_str()).or_default() += 1;
            }
        }
        let best = counts.into_iter().max_by_key(|(n, c)| (*c, std::cmp::Reverse(*n))).map(|(n, _)| n.to_string());
        return Answer::Text(best.unwrap_or_else(|| "Human".into()));
    }
    if let Some(name) = card_name(game, seat, message) {
        return Answer::Text(name);
    }
    Answer::Text(String::new())
}

/// "Choose a card name" (Pithing Needle, Phyrexian Revoker: the chosen name's activated abilities other than mana
/// abilities can't be activated): an opponent's card that fits the question, seen in a public zone, best one whose
/// abilities it could activate from where it is, then their lands, and never one of the seat's own. Nothing seen:
/// Island when a land fits, else any fitting card that isn't the seat's. None when the message isn't a card name
/// question.
fn card_name(game: &Game, seat: Seat, message: &str) -> Option<String> {
    game.objs.first()?.def.fits_name_question(message)?;
    let fits = |o: &Obj| o.def.fits_name_question(message) == Some(true);
    let mine: Vec<&str> = game
        .objs
        .iter()
        .filter(|o| game.is_ally(seat, o.owner) && o.zone != Zone::Library)
        .map(|o| o.def.name.as_str())
        .collect();
    let theirs = |o: &&Arc<Obj>| !game.is_ally(seat, o.owner) && fits(o) && !mine.contains(&o.def.name.as_str());
    let mut scores: HashMap<&str, usize> = HashMap::new();
    for o in game.objs.iter().filter(theirs) {
        if !matches!(o.zone, Zone::Battlefield | Zone::Graveyard | Zone::Exile) {
            continue;
        }
        let usable = o.def.abilities.iter().filter(|a| a.activated().is_some()).any(|a| match o.zone {
            Zone::Battlefield => !a.from_hand() && !a.from_graveyard(),
            Zone::Graveyard => a.from_graveyard(),
            _ => false,
        });
        let any = o.def.abilities.iter().any(|a| a.activated().is_some());
        let land = o.def.is(CardType::Land) && o.zone == Zone::Battlefield;
        let score = if usable {
            100
        } else if any {
            10
        } else if land {
            1
        } else {
            0
        };
        if score > 0 {
            *scores.entry(o.def.name.as_str()).or_default() += score;
        }
    }
    let best = scores.into_iter().max_by_key(|(n, c)| (*c, std::cmp::Reverse(*n))).map(|(n, _)| n.to_string());
    let island = ["Card name", "Choose a card name", "Land card name", "Choose a land card name"].contains(&message);
    best.or_else(|| island.then(|| "Island".to_string()))
        .or_else(|| game.objs.iter().filter(theirs).map(|o| o.def.name.clone()).min())
        .or_else(|| Some(String::new()))
}

/// Catches a question asked again since the last priority question (an answer the engine ignored, one that toggles,
/// or two questions taking turns): each repeat gets an answer not given to it yet, then one that ends it.
#[derive(Default)]
pub struct Repeats {
    asked: Vec<(Seat, Query, Vec<Answer>)>,
}

impl Repeats {
    /// Whether `q` was asked since the last priority question
    pub fn is_repeat(&self, seat: Seat, q: &Query) -> bool {
        self.asked.iter().any(|(s, l, _)| *s == seat && l == q)
    }

    /// A priority question: the ones after it are asked for the first time
    pub fn clear(&mut self) {
        self.asked.clear();
    }

    pub fn guard(&mut self, seat: Seat, q: &Query, proposed: Answer, options: &[Answer]) -> Answer {
        // a priority question coming back is normal (each play comes back to it): the policy's own check handles it
        if matches!(q, Query::Priority { .. }) {
            self.clear();
            return proposed;
        }
        let Some(i) = self.asked.iter().position(|(s, l, _)| *s == seat && l == q) else {
            self.asked.push((seat, q.clone(), vec![proposed.clone()]));
            return proposed;
        };
        let given = &mut self.asked[i].2;
        let a = std::iter::once(proposed)
            .chain(options.iter().cloned())
            .find(|a| !given.contains(a))
            .unwrap_or_else(|| finish(q, given.len(), options));
        given.push(a.clone());
        a
    }
}

/// An answer that ends a question: done, cancel, or (asked too often) stop.
fn finish(q: &Query, tries: usize, options: &[Answer]) -> Answer {
    if tries > 40 {
        return Answer::Stop;
    }
    match q {
        Query::Attackers { .. } | Query::Blockers { .. } => Answer::Bool(true),
        Query::ChooseMode { .. } => Answer::ModeDone,
        Query::Amount { min, .. } => Answer::Int(*min),
        Query::Choice { choices, .. } => choices.first().map(|c| Answer::Text(c.clone())).unwrap_or(Answer::Stop),
        // a required choice can't be left: pick again (Java asks until the choice is made)
        Query::Target { required: true, .. } | Query::Cards { required: true, .. } => {
            options.get(tries % options.len().max(1)).cloned().unwrap_or(Answer::Stop)
        }
        _ => Answer::Bool(false),
    }
}

/// What a card's spell (or an ability) does, as far as the quick answers care: read from its rule text and the names
/// of its effects
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Kind {
    /// counters a spell
    pub counter: bool,
    /// destroys, exiles, damages, shrinks, bounces or fights a creature
    pub removal: bool,
    /// fixed damage it deals, and whether a player can be its target
    pub damage: Option<i32>,
    pub face: bool,
    /// makes a creature bigger or better for the turn
    pub pump: bool,
    /// power boost granted by a pump spell (e.g. +3 for Giant Growth)
    pub pump_power: Option<i32>,
    /// draws or looks for cards
    pub draw: bool,
    /// a land or permanent that becomes a creature (Mutavault)
    pub animate: bool,
    /// destroys or damages every creature
    pub sweeper: bool,
    /// primarily grants hexproof, indestructible, shroud, protection, phasing, or regeneration
    pub protection: bool,
    /// protection spell that prevents combat damage / destruction (indestructible, protection from, regenerate, phase out)
    pub combat_protection: bool,
}

/// The kind of a card's spell (memoized per thread to avoid repeated string/Debug allocations in hot loops)
pub fn spell_kind(def: &playmat_engine::card::CardDef) -> Kind {
    thread_local! {
        static CACHE: std::cell::RefCell<HashMap<(usize, u32), Kind>> = std::cell::RefCell::new(HashMap::with_capacity(512));
    }
    let key = (def as *const playmat_engine::card::CardDef as usize, crate::obs::card_id(&def.name));
    CACHE.with(|c| {
        if let Some(&k) = c.borrow().get(&key) {
            return k;
        }
        let k = kind_of(&def.spell.rule.to_lowercase(), &format!("{:?}", def.spell.effects));
        let mut map = c.borrow_mut();
        if map.len() >= 4096 {
            map.clear();
        }
        map.insert(key, k);
        k
    })
}

/// The kind of a card's ability, by its index
pub fn ability_kind(def: &playmat_engine::card::CardDef, i: usize) -> Kind {
    match def.abilities.get(i) {
        Some(a) => {
            let debug = format!("{a:?}");
            let rule = a.activated().map(|(r, ..)| r.to_lowercase()).unwrap_or_default();
            kind_of(&rule, &debug)
        }
        None => Kind::default(),
    }
}

fn kind_of(rule: &str, effects: &str) -> Kind {
    let damage = rule.find(" deals ").and_then(|at| {
        let rest = &rule[at + 7..];
        let n: String = rest.chars().take_while(|c| c.is_ascii_digit()).collect();
        n.parse::<i32>().ok().filter(|_| rest.contains("damage"))
    });
    let face = damage.is_some()
        && (rule.contains("any target")
            || rule.contains("target player")
            || rule.contains("target opponent")
            || rule.contains("each opponent"));
    let sweeper = rule.contains("destroy all creatures")
        || rule.contains("each creature")
        || effects.contains("DestroyAllEffect")
        || effects.contains("DamageAllEffect");
    let pump = (rule.contains("target creature gets +")
        || rule.contains("target attacking creature gets +")
        || effects.contains("BoostTargetEffect"))
        && !rule.contains("gets -");
    let pump_power = if pump {
        rule.find("gets +").and_then(|at| {
            let rest = &rule[at + 6..];
            let n: String = rest.chars().take_while(|c| c.is_ascii_digit()).collect();
            n.parse::<i32>().ok()
        })
    } else {
        None
    };
    let counter = rule.contains("counter target") || effects.contains("CounterTargetEffect");
    let draw = rule.contains("draw") || rule.contains("look at the top");
    let removal = !sweeper
        && (rule.contains("destroy target")
            || rule.contains("exile target")
            || (damage.is_some() && (rule.contains("target creature") || rule.contains("any target")))
            || rule.contains("target creature an opponent controls gets -")
            || rule.contains("target creature gets -")
            || rule.contains("fights")
            || rule.contains("to its owner's hand")
            || effects.contains("DestroyTargetEffect")
            || effects.contains("ExileTargetEffect")
            || effects.contains("FightTargetsEffect"));
    let grants_indestructible = rule.contains("gain indestructible")
        || rule.contains("gains indestructible")
        || effects.contains("IndestructibleAbility");
    let grants_hexproof_shroud = rule.contains("gain hexproof")
        || rule.contains("gains hexproof")
        || rule.contains("gain shroud")
        || rule.contains("gains shroud")
        || effects.contains("HexproofAbility")
        || effects.contains("ShroudAbility");
    let grants_protection_or_phase = rule.contains("protection from")
        || rule.contains("phase out")
        || rule.contains("phases out")
        || rule.contains("regenerate target")
        || effects.contains("ProtectionAbility")
        || effects.contains("PhaseOutEffect")
        || effects.contains("RegenerateTargetEffect");
    let combat_protection = grants_indestructible || grants_protection_or_phase;
    let protection = (grants_indestructible || grants_hexproof_shroud || grants_protection_or_phase)
        && !pump
        && !draw
        && !removal
        && !sweeper
        && !counter
        && damage.is_none()
        && !rule.contains("create ")
        && !effects.contains("CreateTokenEffect");
    Kind {
        counter,
        removal,
        damage,
        face,
        pump,
        pump_power,
        draw,
        animate: effects.contains("BecomesCreatureSourceEffect"),
        sweeper,
        protection,
        combat_protection,
    }
}

impl Policy {
    /// The stronger quick answers (`Config::playout` 2):
    /// - with an opponent's spell on the stack: a counterspell when the spell is worth one, else pass;
    /// - in its own main phase with an empty stack: a land, burn to the face when that's lethal, its most expensive
    ///   spell (counters, tricks and sweepers that would hit more of its own creatures held back), a planeswalker's
    ///   loyalty ability, an equip, and before combat a land that becomes a creature when it can attack;
    /// - in combat: removal on an attacker, a pump on a blocked attacker or on a blocker;
    /// - at the end of the opponent's turn: flash creatures, removal and card draw with the mana left.
    fn priority_v2(&mut self, game: &Game, seat: Seat, playable: &[ObjId]) -> Answer {
        let opps = living_opponents(game, seat);
        let opp = best_attack_target(game, seat, &opps).unwrap_or_else(|| game.opponent(seat));
        let min_opp_life = opps.iter().map(|&s| game.player(s).life).min().unwrap_or_else(|| game.player(opp).life);
        let mine = game.active == Some(seat);
        let step = game.step;
        let own: Vec<ObjId> = playable
            .iter()
            .copied()
            .filter(|id| {
                let o = game.obj(*id);
                o.controller == seat || o.owner == seat
            })
            .collect();
        let castable: Vec<ObjId> = own
            .iter()
            .copied()
            .filter(|id| matches!(game.obj(*id).zone, Zone::Hand | Zone::Command | Zone::Graveyard | Zone::Exile))
            .collect();
        let kind = |id: ObjId| spell_kind(&game.obj(id).def);
        let is = |id: ObjId, t: CardType| game.obj(id).def.types.contains(&t);
        let instant_speed = |id: ObjId| {
            is(id, CardType::Instant)
                || game
                    .obj(id)
                    .def
                    .abilities
                    .iter()
                    .any(|a| matches!(a, playmat_engine::card::AbilityDef::FlashAbility))
        };
        let creatures = |s: Seat| -> Vec<ObjId> {
            game.battlefield
                .iter()
                .copied()
                .filter(|id| game.obj(*id).controller == s && game.has_type(*id, CardType::Creature))
                .collect()
        };
        let opp_creatures_total = game
            .battlefield
            .iter()
            .filter(|&&id| !game.is_ally(seat, game.obj(id).controller) && game.has_type(id, CardType::Creature))
            .count();

        let pb = self.playbook.as_deref();
        let min_counter_mv = pb.map_or(2, |p| p.min_counter_mv);

        // the stack: answer an opponent's spell or ability, or let it resolve
        if let Some(top) = game.stack.last() {
            if !game.is_ally(seat, top.controller) {
                let spell = &game.obj(top.card).def;
                let top_kind = match top.ability {
                    Some((i, _)) => ability_kind(spell, i),
                    None => spell_kind(spell),
                };
                if top.ability.is_none() {
                    let worth = spell.mana_value() >= min_counter_mv
                        || spell.types.contains(&CardType::Planeswalker)
                        || top_kind.removal
                        || top_kind.sweeper;
                    if worth {
                        if let Some(c) = castable.iter().copied().find(|c| {
                            let name = game.obj(*c).def.name.as_str();
                            kind(*c).counter || pb.is_some_and(|p| p.has_role(name, "counter"))
                        }) {
                            return Answer::Obj(c);
                        }
                    }
                }
                let targets_mine = top.targets.iter().flatten().any(|t| match t {
                    playmat_engine::state::Target::Obj(oid) => game.obj(*oid).controller == seat,
                    playmat_engine::state::Target::Player(p) => *p == seat,
                });
                let threatens_board = top_kind.sweeper || top_kind.removal || targets_mine;
                let has_nonland = game
                    .battlefield
                    .iter()
                    .any(|id| game.obj(*id).controller == seat && !game.has_type(*id, CardType::Land));
                if threatens_board && has_nonland {
                    if let Some(c) = castable.iter().copied().find(|c| instant_speed(*c) && kind(*c).protection) {
                        return Answer::Obj(c);
                    }
                }
            }
            return Answer::Bool(false);
        }

        let combat = matches!(step, Some(Step::DeclareAttackers) | Some(Step::DeclareBlockers));
        if combat {
            let attackers = rules::attackers(game);
            let opp_attackers = attackers.iter().any(|&a| !game.is_ally(seat, game.obj(a).controller));
            if !mine && opp_attackers {
                // instant-speed cards scripted for opponent's attackers (e.g. The Wandering Emperor) or removal
                if let Some(c) = castable.iter().copied().find(|c| {
                    let name = game.obj(*c).def.name.as_str();
                    instant_speed(*c)
                        && (kind(*c).removal
                            || pb.is_some_and(|p| {
                                p.rule(name).is_some_and(|r| {
                                    r.hold_for_step == Some(crate::playbook::HoldStep::CombatAttackers)
                                }) && !p.should_hold_card(name, game, seat)
                            }))
                }) {
                    return Answer::Obj(c);
                }
            }
            if step == Some(Step::DeclareBlockers) {
                let fighting = attackers.iter().any(|a| {
                    let o = game.obj(*a);
                    (mine && o.blocked) || (!mine && o.blocked_by.iter().any(|&b| game.obj(b).controller == seat))
                });
                let has_unblocked = mine && attackers.iter().any(|a| !game.obj(*a).blocked);
                let unblocked_dmg: i32 =
                    if has_unblocked { attackers.iter().map(|a| incoming_player_damage(game, *a)).sum() } else { 0 };
                let opp_life = min_opp_life;
                if let Some(c) = castable.iter().copied().find(|c| {
                    if !instant_speed(*c) {
                        return false;
                    }
                    let k = kind(*c);
                    if k.protection && k.combat_protection && fighting {
                        return true;
                    }
                    if !k.pump {
                        return false;
                    }
                    if fighting {
                        return true;
                    }
                    has_unblocked && unblocked_dmg + k.pump_power.unwrap_or(2) >= opp_life
                }) {
                    return Answer::Obj(c);
                }
            }
            return Answer::Bool(false);
        }

        if !mine {
            // the opponent's end step: use the mana left (including Playbook eot_instant / Collected Company / draw /
            // safe instant-speed token generators like Krenko)
            if step == Some(Step::EndTurn) {
                if let Some(gen) = own.iter().copied().find(|&id| {
                    let o = game.obj(id);
                    o.zone == Zone::Battlefield
                        && !o.tapped
                        && o.def.abilities.iter().enumerate().any(|(i, _)| {
                            o.def.abilities[i].activated().is_some_and(|(_, _, _, _, sorcery)| !sorcery)
                                && ability_creates_tokens_safely(&o.def, i, game, seat)
                        })
                }) {
                    return Answer::Obj(gen);
                }
                let opp_creatures = opp_creatures_total > 0;
                let pick = castable
                    .iter()
                    .copied()
                    .filter(|c| instant_speed(*c) && !is(*c, CardType::Land))
                    .filter(|c| {
                        let name = game.obj(*c).def.name.as_str();
                        if pb.is_some_and(|p| p.should_hold_card(name, game, seat)) {
                            return false;
                        }
                        let k = kind(*c);
                        let eot_tagged = pb.is_some_and(|p| {
                            p.has_role(name, "eot_instant")
                                || p.rule(name)
                                    .is_some_and(|r| r.hold_for_step == Some(crate::playbook::HoldStep::OppEndStep))
                        });
                        eot_tagged || (k.removal && opp_creatures) || k.draw || is(*c, CardType::Creature)
                    })
                    .max_by_key(|c| game.obj(*c).def.mana_value());
                if let Some(c) = pick {
                    return Answer::Obj(c);
                }
            }
            return Answer::Bool(false);
        }

        // BeginCombat: crew haste/ready Vehicles before DeclareAttackers (e.g. Parhelion II returned by Greasefang)
        if step == Some(Step::BeginCombat) {
            if let Some(veh) = profitable_vehicle_to_crew(game, seat, &own) {
                return Answer::Obj(veh);
            }
            return Answer::Bool(false);
        }

        // its own turn, outside combat
        if !step.is_some_and(|s| s.is_main()) {
            return Answer::Bool(false);
        }
        if let Some(land) =
            castable.iter().copied().find(|id| is(*id, CardType::Land) && game.obj(*id).zone == Zone::Hand)
        {
            return Answer::Obj(land);
        }
        // Destroy opponent creature-destroying locks (e.g. Lethal Vapors) via their ANY-player ability before
        // casting creatures into them, as long as skipping a turn isn't immediately lethal on board.
        let has_creature_to_cast = castable.iter().copied().any(|id| is(id, CardType::Creature));
        if has_creature_to_cast {
            if let Some(vapors) = opponent_creature_hate_to_destroy(game, seat, playable) {
                return Answer::Obj(vapors);
            }
        }
        let opp_creature_hate = has_opponent_creature_entry_destroy(game, seat);
        // burn to the face when lethal or any living opponent is within the Playbook's burn-face threshold
        let opp_life = min_opp_life;
        let burn_threshold = pb.map_or(0, |p| p.burn_face_threshold_life);
        let burn: Vec<ObjId> =
            castable.iter().copied().filter(|c| kind(*c).face && kind(*c).damage.is_some()).collect();
        let total: i32 = burn.iter().map(|c| kind(*c).damage.unwrap_or(0)).sum();
        if total >= opp_life || (burn_threshold > 0 && opp_life <= burn_threshold && !burn.is_empty()) {
            if let Some(c) = burn.iter().copied().max_by_key(|c| kind(*c).damage) {
                return Answer::Obj(c);
            }
        }
        let my_count = creatures(seat).len();
        let opp_count = opp_creatures_total;
        let my_life = game.player(seat).life;
        let avail_mana = crate::playbook::available_mana(game, seat);
        let reserve = pb.map_or(0, |p| p.reserve_mana(game, seat, &castable));
        let precombat = step == Some(Step::PrecombatMain);
        let has_attackers = precombat
            && creatures(seat).iter().any(|id| {
                let o = game.obj(*id);
                !o.tapped && (!o.sick || game.has_ability(*id, &playmat_engine::card::AbilityDef::HasteAbility))
            });
        let sweeper_net = pb.map_or(1, |p| p.sweeper_min_net_creatures);
        let sweeper_life = pb.map_or(0, |p| p.sweeper_emergency_life);

        let spell = castable
            .iter()
            .copied()
            .filter(|c| {
                let o = game.obj(*c);
                let name = o.def.name.as_str();
                let k = kind(*c);
                if is(*c, CardType::Land) || k.counter || pb.is_some_and(|p| p.has_role(name, "counter")) {
                    return false;
                }
                if pb.is_some_and(|p| p.should_hold_card(name, game, seat)) {
                    return false;
                }
                // don't walk creatures into an active Lethal Vapors if we couldn't/didn't remove it first
                if opp_creature_hate && is(*c, CardType::Creature) {
                    return false;
                }
                // tricks and protection spells wait for combat or threats on the stack
                if (k.pump || k.protection) && !is(*c, CardType::Creature) {
                    return false;
                }
                // a sweeper when net opponent creatures meet threshold, or emergency life
                let is_sweeper = k.sweeper || pb.is_some_and(|p| p.has_role(name, "sweeper"));
                if is_sweeper {
                    let net = opp_count as i32 - my_count as i32;
                    let emergency = sweeper_life > 0 && my_life <= sweeper_life && opp_count > 0;
                    if net < sweeper_net && !emergency {
                        return false;
                    }
                }
                // removal needs something to remove
                if k.removal && !k.face && opp_count == 0 && !is(*c, CardType::Creature) {
                    return false;
                }
                // Playbook instant-speed mana discipline: don't tap out of reserved counter/EOT mana
                if reserve > 0 && !is_sweeper {
                    let mv = o.def.mana_value();
                    let is_eot = pb.is_some_and(|p| p.has_role(name, "eot_instant"));
                    if is_eot || avail_mana.saturating_sub(mv) < reserve {
                        return false;
                    }
                }
                // Playbook main-2 creature discipline: attack first before deploying non-haste, non-lord creatures
                if precombat && has_attackers && is(*c, CardType::Creature) {
                    let haste =
                        o.def.abilities.iter().any(|a| matches!(a, playmat_engine::card::AbilityDef::HasteAbility));
                    let prefer_m1 = pb.is_some_and(|p| {
                        p.has_role(name, "lord")
                            || p.has_role(name, "haste")
                            || p.rule(name).is_some_and(|r| r.prefer_before_combat)
                    });
                    let defer_m2 =
                        pb.is_some_and(|p| p.cast_creatures_main2 || p.rule(name).is_some_and(|r| r.prefer_main2));
                    if defer_m2 && !haste && !prefer_m1 {
                        return false;
                    }
                }
                true
            })
            .max_by_key(|c| {
                let o = game.obj(*c);
                let rank = pb.map_or(usize::MAX, |p| p.play_rank(&o.def.name));
                (std::cmp::Reverse(rank), o.def.mana_value())
            });
        if let Some(c) = spell {
            return Answer::Obj(c);
        }
        // permanents' abilities: planeswalkers, equipment, vehicles, token generators (e.g. Krenko), lands that animate
        for id in own.iter().copied().filter(|id| game.obj(*id).zone == Zone::Battlefield) {
            let o = game.obj(id);
            if o.def.types.contains(&CardType::Planeswalker) && o.loyalty_used == 0 {
                return Answer::Obj(id);
            }
            if game.has_subtype(id, "Equipment") && game.attached(id).is_none() && my_count > 0 {
                return Answer::Obj(id);
            }
            let animates = o.def.abilities.iter().enumerate().any(|(i, _)| ability_kind(&o.def, i).animate);
            if animates
                && step == Some(Step::PrecombatMain)
                && !game.has_type(id, CardType::Creature)
                && !o.tapped
                && game.turn > o.entered_turn
            {
                return Answer::Obj(id);
            }
            if !o.tapped
                && (!game.has_type(id, CardType::Creature)
                    || !o.sick
                    || game.has_ability(id, &AbilityDef::HasteAbility))
                && (step == Some(Step::PostcombatMain) || game.has_ability(id, &AbilityDef::HasteAbility))
                && o.def.abilities.iter().enumerate().any(|(i, _)| ability_creates_tokens_safely(&o.def, i, game, seat))
            {
                return Answer::Obj(id);
            }
        }
        if step == Some(Step::PrecombatMain) {
            if let Some(veh) = profitable_vehicle_to_crew(game, seat, &own) {
                return Answer::Obj(veh);
            }
        }
        Answer::Bool(false)
    }

    /// Targets the stronger answers pick differently: lethal burn to the face, damage to a creature it kills (the
    /// best such, attacking first), and in combat help for its own creature that is fighting. `None`: as before.
    fn target_v2(
        &mut self,
        game: &Game,
        seat: Seat,
        players: &[Seat],
        objs: &[ObjId],
        harmful: bool,
    ) -> Option<Answer> {
        let top = game.stack.last()?;
        let def = game.item_def(top);
        let k = match top.ability {
            Some((i, _)) => ability_kind(def, i),
            None => spell_kind(def),
        };
        let opp_players: Vec<Seat> = players.iter().copied().filter(|&p| !game.is_ally(seat, p)).collect();
        let theirs: Vec<ObjId> =
            objs.iter().copied().filter(|o| !game.is_ally(seat, game.obj(*o).controller)).collect();
        if harmful {
            if let Some(n) = k.damage {
                if let Some(lethal_opp) = opp_players.iter().copied().find(|&p| n >= game.player(p).life) {
                    return Some(Answer::Player(lethal_opp));
                }
                // the best creature the damage kills, an attacker first
                let kills = theirs
                    .iter()
                    .copied()
                    .filter(|o| game.obj(*o).zone == Zone::Battlefield && game.has_type(*o, CardType::Creature))
                    .filter(|o| game.power_toughness(*o).1 - game.obj(*o).damage <= n)
                    .max_by_key(|o| (game.obj(*o).attacking.is_some(), eval::permanent_score(game, *o)));
                if let Some(o) = kills {
                    return Some(Answer::Obj(o));
                }
                if let Some(opp) = best_attack_target(game, seat, &opp_players).or_else(|| opp_players.first().copied())
                {
                    return Some(Answer::Player(opp));
                }
            }
            // in combat, an attacker first
            let attacking = theirs
                .iter()
                .copied()
                .filter(|o| game.obj(*o).attacking.is_some())
                .max_by_key(|o| eval::permanent_score(game, *o));
            return attacking.map(Answer::Obj);
        }
        // help: lethal pump on an unblocked attacker first, else its own creature in a fight
        if k.pump && matches!(game.step, Some(Step::DeclareBlockers)) && game.active == Some(seat) {
            let attackers = rules::attackers(game);
            let unblocked_dmg: i32 = attackers.iter().map(|a| incoming_player_damage(game, *a)).sum();
            let opps = living_opponents(game, seat);
            let opp_life = opps.iter().map(|&p| game.player(p).life).min().unwrap_or(i32::MAX);
            let boost = k.pump_power.unwrap_or(2);
            let lethal_unblocked = objs
                .iter()
                .copied()
                .filter(|o| {
                    let x = game.obj(*o);
                    x.controller == seat && x.attacking.is_some() && !x.blocked && x.attacking_pw.is_none()
                })
                .filter(|o| {
                    let mult = if game.has_ability(*o, &AbilityDef::DoubleStrikeAbility) { 2 } else { 1 };
                    unblocked_dmg + boost * mult >= opp_life
                })
                .max_by_key(|o| {
                    (game.has_ability(*o, &AbilityDef::DoubleStrikeAbility), eval::permanent_score(game, *o))
                });
            if let Some(o) = lethal_unblocked {
                return Some(Answer::Obj(o));
            }
        }
        let fighting = objs
            .iter()
            .copied()
            .filter(|o| {
                let x = game.obj(*o);
                x.controller == seat && (x.attacking.is_some() || !x.blocking.is_empty())
            })
            .max_by_key(|o| {
                let x = game.obj(*o);
                (x.blocked || !x.blocking.is_empty(), eval::permanent_score(game, *o))
            });
        fighting.map(Answer::Obj)
    }
}

/// A planeswalker's loyalty ability: the minus one that keeps it alive when an opponent has a creature for it to
/// remove, else its plus ability, else the first
fn loyalty_ability(game: &Game, seat: Seat, source: ObjId, abilities: &[usize]) -> Option<Answer> {
    let o = game.obj(source);
    if !o.def.types.contains(&CardType::Planeswalker) {
        return None;
    }
    let loyalty = o.counter("loyalty");
    let cost = |i: usize| -> Option<i32> {
        match o.def.abilities.get(i)? {
            playmat_engine::card::AbilityDef::LoyaltyAbility { cost, .. } => cost.iter().find_map(|c| match c {
                playmat_engine::card::CostDef::PayLoyaltyCost { amount } => Some(*amount),
                _ => None,
            }),
            _ => None,
        }
    };
    let opp_creatures = game
        .battlefield
        .iter()
        .any(|id| !game.is_ally(seat, game.obj(*id).controller) && game.has_type(*id, CardType::Creature));
    let minus = abilities
        .iter()
        .copied()
        .filter(|i| cost(*i).is_some_and(|c| c < 0 && loyalty + c > 0))
        .filter(|i| ability_kind(&o.def, *i).removal && opp_creatures)
        .min_by_key(|i| cost(*i));
    let plus = abilities.iter().copied().filter(|i| cost(*i).is_some_and(|c| c >= 0)).max_by_key(|i| cost(*i));
    minus.or(plus).or(abilities.first().copied()).map(|i| Answer::Ability(source, i))
}

/// True when an opponent controls a permanent that automatically destroys creatures entering the battlefield
/// (such as Lethal Vapors).
fn has_opponent_creature_entry_destroy(game: &Game, seat: Seat) -> bool {
    game.battlefield.iter().copied().any(|id| {
        let o = game.obj(id);
        !game.is_ally(seat, o.controller) && is_creature_entry_destroy(&o.def)
    })
}

fn is_creature_entry_destroy(def: &playmat_engine::card::CardDef) -> bool {
    def.abilities.iter().any(|a| {
        matches!(
            a,
            AbilityDef::TriggeredAbility {
                on: playmat_engine::card::Trigger::EntersAll { .. },
                effects,
                ..
            } if effects.iter().any(|e| matches!(
                e,
                EffectDef::DestroyTargetEffect | EffectDef::DestroyAllEffect { .. }
            ))
        )
    })
}

/// Returns an opponent-controlled creature-destroying lock (like Lethal Vapors) whose ANY-player ability destroys
/// itself when the AI has creatures waiting to be cast and skipping one turn isn't immediately lethal on board.
fn opponent_creature_hate_to_destroy(game: &Game, seat: Seat, playable: &[ObjId]) -> Option<ObjId> {
    if !game.stack.is_empty() || game.active != Some(seat) || !game.step.is_some_and(|s| s.is_main()) {
        return None;
    }
    let has_creature_in_hand = playable.iter().copied().any(|id| {
        let o = game.obj(id);
        matches!(o.zone, Zone::Hand | Zone::Command) && o.owner == seat && o.def.types.contains(&CardType::Creature)
    });
    if !has_creature_in_hand {
        return None;
    }
    // Don't skip a turn if the opponent already represents lethal power on board.
    let opp_power: i32 = game
        .battlefield
        .iter()
        .copied()
        .filter(|&id| !game.is_ally(seat, game.obj(id).controller) && game.has_type(id, CardType::Creature))
        .map(|id| game.power_toughness(id).0.max(0))
        .sum();
    if opp_power >= game.player(seat).life {
        return None;
    }
    playable.iter().copied().find(|&id| {
        let o = game.obj(id);
        o.zone == Zone::Battlefield
            && !game.is_ally(seat, o.controller)
            && is_creature_entry_destroy(&o.def)
            && o.def.abilities.iter().any(|a| {
                a.may_activate().is_some_and(|m| m.eq_ignore_ascii_case("ANY"))
                    && a.activated().is_some()
                    && match a {
                        AbilityDef::SimpleActivatedAbility { effects, .. }
                        | AbilityDef::ActivateAsSorceryActivatedAbility { effects, .. } => effects.iter().any(|e| {
                            matches!(e, EffectDef::DestroySourceEffect)
                                || matches!(e, EffectDef::CardEffect { handler, .. } if format!("{handler:?}").contains("DestroySourceEffect"))
                        }),
                        _ => false,
                    }
            })
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::duel::{new_duel, Deck};

    /// A card name goes to the opponent's card with an activated ability, never one of the seat's own
    #[test]
    fn names_the_opponents_activated_card() {
        let db = playmat_engine::cards();
        let mine = Deck::parse("a", "20 Plains\n1 Aether Vial");
        let theirs = Deck::parse("b", "20 Plains\n1 Aether Vial\n1 Arid Mesa");
        let mut game = new_duel(&db, [&mine, &theirs], 1, 0).unwrap();
        let on = |game: &Game, seat: Seat, name: &str| {
            game.objs.iter().find(|o| o.owner == seat && o.def.name == name && o.zone != Zone::Battlefield).unwrap().id
        };
        let id = on(&game, 0, "Aether Vial");
        game.move_to(id, Zone::Library);
        for name in ["Aether Vial", "Arid Mesa", "Plains"] {
            let id = on(&game, 1, name);
            game.move_to(id, Zone::Battlefield);
        }
        assert_eq!(card_name(&game, 0, "Card name").unwrap(), "Aether Vial");
        assert_eq!(card_name(&game, 0, "Land card name").unwrap(), "Arid Mesa");
        assert_eq!(card_name(&game, 0, "Choose a nonland card name").unwrap(), "Aether Vial");
        // the seat's own Aether Vial, in its hand, isn't named
        let id = on(&game, 0, "Aether Vial");
        game.move_to(id, Zone::Hand);
        assert_eq!(card_name(&game, 0, "Card name").unwrap(), "Arid Mesa");
        // nothing of theirs seen: Island
        assert_eq!(card_name(&game, 1, "Card name").unwrap(), "Island");
        // not a name question: none
        assert_eq!(card_name(&game, 0, "Choose a color"), None);
    }

    /// Replicate's question is declined, by the quick answer and by the search (`Outcome.AIDontUseIt`): the engine
    /// asks again after every yes, so an AI that says yes is asked forever (game 5b6e1d86 on 2026-11-16)
    #[test]
    fn the_ai_declines_to_replicate() {
        use playmat_engine::decide::Decider;
        let db = playmat_engine::cards();
        let deck = Deck::parse("d", "20 Island\n4 Consign to Memory");
        let game = new_duel(&db, [&deck, &deck], 1, 0).unwrap();
        let q = Query::YesNo { message: "Pay 1 time Replicate {1} ?".into() };
        assert_eq!(Policy::default().answer(&game, 0, &q), Answer::Bool(false));
        let mut table = crate::search::Table::new(vec![Some(crate::search::Config::default()), None]);
        assert_eq!(table.answer(&game, 0, &q), Answer::Bool(false));
        // other questions still get a yes
        let other = Query::YesNo { message: "Pay Kicker {2} ?".into() };
        assert_eq!(Policy::default().answer(&game, 0, &other), Answer::Bool(true));
    }

    /// The AI never pays lethal life for Phyrexian costs like Norn's Annex and prefers colored mana when available (#419)
    #[test]
    fn the_ai_does_not_pay_lethal_phyrexian_life_and_prefers_mana() {
        use playmat_engine::decide::Decider;
        let db = playmat_engine::cards();
        let deck = Deck::parse("d", "20 Plains");
        let mut game = new_duel(&db, [&deck, &deck], 1, 0).unwrap();
        let q = Query::YesNo { message: "Pay 2 life instead of {W}?".into() };

        // at 2 life, paying 2 life is lethal: both policy and search decline
        game.player_mut(0).life = 2;
        assert_eq!(Policy::default().answer(&game, 0, &q), Answer::Bool(false));
        let mut table = crate::search::Table::new(vec![Some(crate::search::Config::default()), None]);
        assert_eq!(table.answer(&game, 0, &q), Answer::Bool(false));

        // at 4 life with no white mana available, policy can pay 2 life
        game.player_mut(0).life = 4;
        assert_eq!(Policy::default().answer(&game, 0, &q), Answer::Bool(true));

        // with an untapped Plains on the battlefield, policy prefers paying {W} over 2 life
        let plains = game.objs.iter().find(|o| o.owner == 0 && o.def.name == "Plains").unwrap().id;
        game.move_to(plains, Zone::Battlefield);
        assert_eq!(Policy::default().answer(&game, 0, &q), Answer::Bool(false));
    }

    #[test]
    fn crew_cost_stops_once_power_met_and_prefers_sick_or_min_sufficient_creature() {
        use playmat_engine::state::StackItem;
        let db = playmat_engine::cards();
        let deck = Deck::parse("d", "20 Forest\n4 Llanowar Elves\n4 Grizzly Bears\n4 Colossal Dreadmaw\n");
        let mut game = new_duel(&db, [&deck, &deck], 7, 0).unwrap();
        let parhelion_def = db.get("Parhelion II").expect("Parhelion II");
        let bear_def = db.get("Grizzly Bears").unwrap();
        let dread_def = db.get("Colossal Dreadmaw").unwrap();
        let elf_def = db.get("Llanowar Elves").unwrap();

        let parhelion = game.create_obj(parhelion_def.clone(), 0, Zone::Battlefield);
        let sick_bear_1 = game.create_obj(bear_def.clone(), 0, Zone::Battlefield);
        game.obj_mut(sick_bear_1).sick = true;
        let sick_bear_2 = game.create_obj(bear_def, 0, Zone::Battlefield);
        game.obj_mut(sick_bear_2).sick = true;
        let healthy_dread = game.create_obj(dread_def, 0, Zone::Battlefield);
        game.obj_mut(healthy_dread).sick = false;
        let healthy_elf = game.create_obj(elf_def, 0, Zone::Battlefield);
        game.obj_mut(healthy_elf).sick = false;
        std::sync::Arc::make_mut(&mut game.battlefield).extend([
            parhelion,
            sick_bear_1,
            sick_bear_2,
            healthy_dread,
            healthy_elf,
        ]);

        let crew_ab_idx = parhelion_def
            .abilities
            .iter()
            .position(|a| {
                a.activated().is_some_and(|(_, _, _, cs, _)| cs.iter().any(|c| matches!(c, CostDef::CrewCost { .. })))
            })
            .expect("Parhelion II Crew ability");
        let zcc = game.obj(parhelion).zcc;
        std::sync::Arc::make_mut(&mut game.stack).push(StackItem {
            ability: Some((crew_ab_idx, zcc)),
            def: Some(parhelion_def),
            ..StackItem::spell(parhelion, 0)
        });
        game.unpaid = Some(0);
        game.mana_paid = Some(0);

        // Step 1: Crew 4 with selected_power=0 -> must pick a summoning-sick 2/2 over healthy 6/6 attacker!
        let q1 = Query::Cards { objs: vec![healthy_dread, healthy_elf, sick_bear_1, sick_bear_2], required: false };
        let a1 = Policy::version(2).answer(&game, 0, &q1);
        assert!(matches!(a1, Answer::Obj(id) if id == sick_bear_1 || id == sick_bear_2), "got {a1:?}");

        // Step 2: sick_bear_1 already chosen (`!objs.contains`) -> selected_power=2, picks sick_bear_2
        let q1b = Query::Cards { objs: vec![healthy_dread, healthy_elf, sick_bear_2], required: false };
        assert_eq!(Policy::version(2).answer(&game, 0, &q1b), Answer::Obj(sick_bear_2));

        // Step 3: both sick 2/2s chosen (`selected_power=4 >= need=4`) -> must return Answer::Bool(false)!
        let q2 = Query::Cards { objs: vec![healthy_dread, healthy_elf], required: false };
        assert_eq!(Policy::version(2).answer(&game, 0, &q2), Answer::Bool(false));
    }

    #[test]
    fn greasefang_begin_combat_and_precombat_crews_haste_vehicle() {
        let db = playmat_engine::cards();
        let deck = Deck::parse("d", "20 Plains\n");
        let mut game = new_duel(&db, [&deck, &deck], 9, 0).unwrap();
        let parhelion_def = db.get("Parhelion II").expect("Parhelion II");
        let greasefang_def = db.get("Greasefang, Okiba Boss").expect("Greasefang, Okiba Boss");
        let parhelion = game.create_obj(parhelion_def, 0, Zone::Battlefield);
        game.obj_mut(parhelion).sick = false; // haste / ready at BeginCombat
        let greasefang = game.create_obj(greasefang_def, 0, Zone::Battlefield);
        game.obj_mut(greasefang).sick = false;
        std::sync::Arc::make_mut(&mut game.battlefield).extend([parhelion, greasefang]);

        game.active = Some(0);
        game.priority = Some(0);
        game.step = Some(Step::BeginCombat);
        let q = Query::Priority { playable: vec![parhelion] };
        assert_eq!(
            Policy::version(2).answer(&game, 0, &q),
            Answer::Obj(parhelion),
            "Greasefang BeginCombat must crew Parhelion II before DeclareAttackers"
        );
    }

    #[test]
    fn omen_dragon_twinmaw_prefers_creature_spell_ability_over_omen_shuffle() {
        let db = playmat_engine::cards();
        let deck = Deck::parse("d", "20 Plains\n20 Mountain\n");
        let mut game = new_duel(&db, [&deck, &deck], 11, 0).unwrap();
        let twinmaw_def = db.get("Twinmaw Stormbrood").expect("Twinmaw Stormbrood");
        let twinmaw = game.create_obj(twinmaw_def, 0, Zone::Hand);
        game.player_mut(0).hand.push(twinmaw);

        // With 6 floating mana, `abilities: [0 (Omen), 1 (Dragon)]` must pick 1 (Dragon), NOT 0 (Omen)!
        game.player_mut(0).mana_pool.colored[0] = 6;
        let q = Query::ChooseAbility { source: twinmaw, abilities: vec![0, 1] };
        assert_eq!(Policy::version(2).answer(&game, 0, &q), Answer::Ability(twinmaw, 1));

        // With only 2 mana (from `cast_allowed_with` offering `[0, 1]`), falls back to 0 (2-MV Omen)
        game.player_mut(0).mana_pool.colored[0] = 2;
        assert_eq!(Policy::version(2).answer(&game, 0, &q), Answer::Ability(twinmaw, 0));
    }

    #[test]
    fn or_cost_yes_no_buttons_avoids_lethal_right_button_as_well_as_left() {
        use playmat_engine::state::StackItem;
        let db = playmat_engine::cards();
        let deck = Deck::parse("d", "20 Forest\n");
        let mut game = new_duel(&db, [&deck, &deck], 13, 0).unwrap();
        game.player_mut(0).life = 2;

        // 1. Formatted OrCost prompt ("{First} or {second}?")
        let q = Query::YesNo { message: "Tap an untapped creature or pay 2 life?".into() };
        let quick = Policy::version(2).answer(&game, 0, &q);
        assert_eq!(quick, Answer::Bool(true), "must choose non-lethal left option when right option is lethal");
        let cands = crate::search::candidates(&game, 0, &q, &quick, 8);
        assert_eq!(cands, vec![Answer::Bool(true)], "search candidates must exclude lethal right option");

        // 2. Committed HEAD OrCost prompt ("pay which cost?") backed by `game.unpaid` + `CostDef::OrCost`
        let mut custom_def = (*db.get("Forest").unwrap()).clone();
        custom_def
            .spell
            .costs
            .push(CostDef::OrCost { costs: vec![CostDef::TapSourceCost, CostDef::PayLifeCost { amount: 2 }] });
        let src = game.create_obj(std::sync::Arc::new(custom_def), 0, Zone::Stack);
        std::sync::Arc::make_mut(&mut game.stack).push(StackItem::spell(src, 0));
        game.unpaid = Some(0);
        let q_head = Query::YesNo { message: "pay which cost?".into() };
        let quick_head = Policy::version(2).answer(&game, 0, &q_head);
        assert_eq!(quick_head, Answer::Bool(true), "HEAD OrCost must also avoid lethal right branch");
        let cands_head = crate::search::candidates(&game, 0, &q_head, &quick_head, 8);
        assert_eq!(cands_head, vec![Answer::Bool(true)]);
    }

    #[test]
    fn holds_heroic_intervention_on_empty_stack_and_casts_against_sweeper() {
        use playmat_engine::state::StackItem;
        let db = playmat_engine::cards();
        let deck = Deck::parse("d", "20 Forest\n");
        let mut game = new_duel(&db, [&deck, &deck], 17, 0).unwrap();
        game.turn = 3;
        game.active = Some(0);
        game.priority = Some(0);
        game.step = Some(Step::PrecombatMain);
        let bear = game.create_obj(db.get("Grizzly Bears").unwrap(), 0, Zone::Battlefield);
        std::sync::Arc::make_mut(&mut game.battlefield).push(bear);
        let hi = game.create_obj(db.get("Heroic Intervention").unwrap(), 0, Zone::Hand);
        game.player_mut(0).hand.push(hi);
        let mut policy = Policy::version(2);
        // Empty stack in Main 1: must NOT cast Heroic Intervention
        assert_eq!(policy.priority(&game, 0, &[hi]), Answer::Bool(false));
        // Opponent casts Wrath of God on the stack: MUST respond with Heroic Intervention
        let wrath = game.create_obj(db.get("Wrath of God").unwrap(), 1, Zone::Stack);
        std::sync::Arc::make_mut(&mut game.stack).push(StackItem::spell(wrath, 1));
        assert_eq!(policy.priority(&game, 0, &[hi]), Answer::Obj(hi));
    }

    #[test]
    fn proliferate_skips_opponent_saga_and_own_minus_one_counters() {
        use playmat_engine::state::StackItem;
        let db = playmat_engine::cards();
        let mut game = Game::new(4, 21);
        let bear = db.get("Grizzly Bears").expect("Grizzly Bears");
        let own_good = game.create_obj(bear.clone(), 0, Zone::Battlefield);
        game.obj_mut(own_good).counters.push(("+1/+1".into(), 1));
        let own_bad = game.create_obj(bear.clone(), 0, Zone::Battlefield);
        game.obj_mut(own_bad).counters.push(("-1/-1".into(), 1));
        let opp_saga = game.create_obj(bear, 2, Zone::Battlefield);
        game.obj_mut(opp_saga).counters.push(("lore".into(), 1));
        std::sync::Arc::make_mut(&mut game.battlefield).extend([own_good, own_bad, opp_saga]);
        game.player_mut(3).counters.push(("poison".into(), 2));

        let mut custom_def = (*db.get("Forest").unwrap()).clone();
        custom_def.spell.effects.push(EffectDef::ProliferateEffect);
        let src = game.create_obj(std::sync::Arc::new(custom_def), 0, Zone::Stack);
        std::sync::Arc::make_mut(&mut game.stack).push(StackItem::spell(src, 0));
        assert!(is_proliferating(&game));

        let mut policy = Policy::version(2);
        // Only bad targets remaining -> must stop proliferating.
        let q_bad = Query::Target { players: vec![], objs: vec![own_bad, opp_saga], required: false };
        assert_eq!(policy.answer(&game, 0, &q_bad), Answer::Bool(false));
        let cands = crate::search::candidates(&game, 0, &q_bad, &Answer::Bool(false), 8);
        assert!(cands.contains(&Answer::Bool(false)));

        // Good own counter vs poisoned opponent -> picks poisoned opponent (250 > 100).
        let q_good = Query::Target { players: vec![3], objs: vec![own_good, own_bad, opp_saga], required: false };
        assert_eq!(policy.answer(&game, 0, &q_good), Answer::Player(3));

        // Own +1/+1 counter alone -> picks own_good.
        let q_own = Query::Target { players: vec![], objs: vec![own_good, own_bad, opp_saga], required: false };
        assert_eq!(policy.answer(&game, 0, &q_own), Answer::Obj(own_good));
    }

    #[test]
    fn casts_commander_from_command_zone_and_activates_krenko_safely() {
        let db = playmat_engine::cards();
        let mut game = Game::new(4, 23);
        let krenko_def = db.get("Krenko, Mob Boss").expect("Krenko, Mob Boss");
        let cmdr = game.create_obj(krenko_def.clone(), 0, Zone::Command);
        game.turn = 4;
        game.active = Some(0);
        game.priority = Some(0);
        game.step = Some(Step::PrecombatMain);
        assert_eq!(Policy::version(1).answer(&game, 0, &Query::Priority { playable: vec![cmdr] }), Answer::Obj(cmdr));
        assert_eq!(Policy::version(2).answer(&game, 0, &Query::Priority { playable: vec![cmdr] }), Answer::Obj(cmdr));

        // With Krenko on the battlefield in Main 2, AI activates his safe token ability.
        let krenko_bf = game.create_obj(krenko_def, 0, Zone::Battlefield);
        game.obj_mut(krenko_bf).sick = false;
        std::sync::Arc::make_mut(&mut game.battlefield).push(krenko_bf);
        game.step = Some(Step::PostcombatMain);
        assert_eq!(
            Policy::version(2).answer(&game, 0, &Query::Priority { playable: vec![krenko_bf] }),
            Answer::Obj(krenko_bf)
        );
        // And on an opponent's end step since Krenko is instant-speed.
        game.active = Some(2);
        game.step = Some(Step::EndTurn);
        assert_eq!(
            Policy::version(2).answer(&game, 0, &Query::Priority { playable: vec![krenko_bf] }),
            Answer::Obj(krenko_bf)
        );
    }

    #[test]
    fn chaos_warp_targets_opponent_and_chirurgeon_protects_own_creature() {
        use playmat_engine::state::StackItem;
        let db = playmat_engine::cards();
        let mut game = Game::new(4, 29);
        let bear = db.get("Grizzly Bears").expect("Grizzly Bears");
        let own_creature = game.create_obj(bear.clone(), 0, Zone::Battlefield);
        let opp3_creature = game.create_obj(bear, 3, Zone::Battlefield);
        std::sync::Arc::make_mut(&mut game.battlefield).extend([own_creature, opp3_creature]);

        // Chaos Warp: tuck/shuffle into library is harmful, must target seat 3's permanent (not own).
        let warp = game.create_obj(db.get("Chaos Warp").expect("Chaos Warp"), 0, Zone::Stack);
        std::sync::Arc::make_mut(&mut game.stack).push(StackItem::spell(warp, 0));
        let q = Query::Target { players: vec![], objs: vec![own_creature, opp3_creature], required: true };
        assert_eq!(Policy::version(2).answer(&game, 0, &q), Answer::Obj(opp3_creature));

        // Goblin Chirurgeon: sacrifice is the COST, regenerate is the EFFECT -> beneficial, must target own creature.
        let chirurgeon_def = db.get("Goblin Chirurgeon").expect("Goblin Chirurgeon");
        let ab_idx = chirurgeon_def
            .abilities
            .iter()
            .position(|a| a.activated().is_some())
            .expect("Goblin Chirurgeon activated ability");
        let chirurgeon = game.create_obj(chirurgeon_def, 0, Zone::Battlefield);
        std::sync::Arc::make_mut(&mut game.battlefield).push(chirurgeon);
        Arc::make_mut(&mut game.stack).clear();
        let mut item = StackItem::spell(chirurgeon, 0);
        item.ability = Some((ab_idx, 0));
        Arc::make_mut(&mut game.stack).push(item);
        let q_regen = Query::Target { players: vec![], objs: vec![opp3_creature, own_creature], required: true };
        assert_eq!(Policy::version(2).answer(&game, 0, &q_regen), Answer::Obj(own_creature));
    }

    #[test]
    fn goblin_swarm_attacks_past_single_blocker() {
        let db = playmat_engine::cards();
        let mut game = Game::new(4, 31);
        let bear = db.get("Grizzly Bears").expect("Grizzly Bears");
        let mut goblins = Vec::new();
        for _ in 0..8 {
            let g = game.create_obj(bear.clone(), 0, Zone::Battlefield);
            game.obj_mut(g).sick = false;
            std::sync::Arc::make_mut(&mut game.battlefield).push(g);
            goblins.push(g);
        }
        // Give every opponent a single 2/2 blocker that trades with any lone attacker.
        for s in 1..4 {
            let b = game.create_obj(bear.clone(), s, Zone::Battlefield);
            game.obj_mut(b).sick = false;
            std::sync::Arc::make_mut(&mut game.battlefield).push(b);
        }
        game.turn = 6;
        game.active = Some(0);
        game.priority = Some(0);
        game.step = Some(Step::DeclareAttackers);
        let ans = Policy::version(2).answer(&game, 0, &Query::Attackers { creatures: goblins });
        assert_eq!(ans, Answer::Text("special".into()), "swarm outnumbering blocker must attack");
    }

    #[test]
    fn activates_opponent_lethal_vapors_before_casting_creature() {
        let db = playmat_engine::cards();
        let mut game = Game::new(2, 41);
        let vapors = game.create_obj(db.get("Lethal Vapors").expect("Lethal Vapors"), 0, Zone::Battlefield);
        std::sync::Arc::make_mut(&mut game.battlefield).push(vapors);
        let bears = game.create_obj(db.get("Grizzly Bears").expect("Grizzly Bears"), 1, Zone::Hand);
        game.player_mut(1).hand.push(bears);
        game.turn = 4;
        game.active = Some(1);
        game.priority = Some(1);
        game.step = Some(Step::PrecombatMain);
        let ans = Policy::version(2).answer(&game, 1, &Query::Priority { playable: vec![vapors, bears] });
        assert_eq!(ans, Answer::Obj(vapors), "AI must destroy Lethal Vapors before casting creatures into it");
    }

    #[test]
    fn thg_ai_partner_never_targets_or_penalizes_teammate() {
        use playmat_engine::state::StackItem;
        let db = playmat_engine::cards();
        let mut game = Game::new(4, 53);
        // Team 0: human (seat 0) + AI partner (seat 1). Team 1: opponents (seats 2, 3).
        game.ally_teams = vec![0, 0, 1, 1];
        let bear = db.get("Grizzly Bears").expect("Grizzly Bears");
        let ally_creature = game.create_obj(bear.clone(), 0, Zone::Battlefield);
        std::sync::Arc::make_mut(&mut game.battlefield).push(ally_creature);

        // AI partner (seat 1) has Stomp (2 damage to any target) on the stack; teammate has a 2/2, opponents have no creatures.
        let bcg = db.get("Bonecrusher Giant").expect("Bonecrusher Giant");
        let stomp_def = bcg.adventure.clone().expect("Stomp adventure face");
        let stomp = game.create_obj(stomp_def, 1, Zone::Stack);
        std::sync::Arc::make_mut(&mut game.stack).push(StackItem::spell(stomp, 1));

        let q = Query::Target { players: vec![0, 1, 2, 3], objs: vec![ally_creature], required: true };
        let ans_v1 = Policy::version(1).answer(&game, 1, &q);
        let ans_v2 = Policy::version(2).answer(&game, 1, &q);
        assert!(
            matches!(ans_v1, Answer::Player(2) | Answer::Player(3)),
            "v1 Stomp must target opponent, not teammate creature: {ans_v1:?}"
        );
        assert!(
            matches!(ans_v2, Answer::Player(2) | Answer::Player(3)),
            "v2 Stomp must target opponent, not teammate creature: {ans_v2:?}"
        );

        // Even when an opponent has a creature alongside the teammate's creature, target the opponent's creature.
        let opp_creature = game.create_obj(bear, 2, Zone::Battlefield);
        std::sync::Arc::make_mut(&mut game.battlefield).push(opp_creature);
        let q2 = Query::Target { players: vec![0, 1, 2, 3], objs: vec![ally_creature, opp_creature], required: true };
        assert_eq!(Policy::version(1).answer(&game, 1, &q2), Answer::Obj(opp_creature));
        assert_eq!(Policy::version(2).answer(&game, 1, &q2), Answer::Obj(opp_creature));

        // Teammate's creature must increase eval and fitted scores for the AI partner, never hurt them.
        let mut without_ally = game.clone();
        std::sync::Arc::make_mut(&mut without_ally.battlefield).retain(|&id| id != ally_creature);
        assert!(
            eval::evaluate(&game, 1) > eval::evaluate(&without_ally, 1),
            "eval::evaluate must value teammate creatures positively in 2HG"
        );
        assert!(
            crate::fitted::evaluate(&game, 1) > crate::fitted::evaluate(&without_ally, 1),
            "fitted::evaluate must value teammate creatures positively in 2HG"
        );

        // Teammate attacking must NOT trigger AI partner to cast instant-speed removal during teammate's combat.
        std::sync::Arc::make_mut(&mut game.stack).clear();
        std::sync::Arc::make_mut(&mut game.battlefield).retain(|&id| id != opp_creature);
        game.obj_mut(ally_creature).attacking = Some(2);
        let bolt = game.create_obj(db.get("Lightning Bolt").expect("Lightning Bolt"), 1, Zone::Hand);
        game.player_mut(1).hand.push(bolt);
        game.turn = 3;
        game.active = Some(0);
        game.priority = Some(1);
        game.step = Some(Step::DeclareAttackers);
        assert_eq!(
            Policy::version(2).answer(&game, 1, &Query::Priority { playable: vec![bolt] }),
            Answer::Bool(false),
            "AI partner must not fire combat removal against teammate's attack"
        );
    }
}
