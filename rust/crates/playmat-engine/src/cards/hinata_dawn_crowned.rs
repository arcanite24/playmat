//! Hinata, Dawn-Crowned: "Flying, trample. Spells you cast cost {1} less to cast for each target. Spells your
//! opponents cast cost {1} more to cast for each target."

use super::*;
use std::cell::Cell;

pub const HANDLERS: &[Handler] = &[
    Handler::cost("HinataDawnCrowned.HinataDawnCrownedOwnEffect", CostKind::Reduce, own_spell, reduce),
    Handler::cost("HinataDawnCrowned.HinataDawnCrownedOpponentsEffect", CostKind::Increase, opponent_spell, increase),
];

fn own_spell(_: &Game, cx: &StaticCx, of: &CostCx) -> bool {
    of.ability.is_none() && of.seat == cx.controller
}

fn opponent_spell(_: &Game, cx: &StaticCx, of: &CostCx) -> bool {
    of.ability.is_none() && cx.opponent(of.seat)
}

fn reduce(game: &Game, _: &StaticCx, of: &CostCx, cost: &mut ManaCost) {
    let n = target_count(game, of);
    cost.generic = cost.generic.saturating_sub(n);
}

fn increase(game: &Game, _: &StaticCx, of: &CostCx, cost: &mut ManaCost) {
    cost.generic += target_count(game, of);
}

/// `HinataDawnCrownedEffectUtility.getTargetCount`: selected distinct targets once the spell is on the stack, or
/// during the playable check `min(allPossibleTargets.size(), max(target.maxNumberOfTargets))`.
fn target_count(game: &Game, of: &CostCx) -> u32 {
    thread_local!(static BUSY: Cell<bool> = const { Cell::new(false) });
    if BUSY.with(|b| b.replace(true)) {
        return 0;
    }
    let out = target_count_inner(game, of);
    BUSY.with(|b| b.set(false));
    out
}

fn target_count_inner(game: &Game, of: &CostCx) -> u32 {
    if game.obj(of.card).zone == Zone::Stack {
        let Some(item) = game.stack.iter().rev().find(|t| t.card == of.card && t.ability.is_none()) else {
            return 0;
        };
        let mut seen: Vec<Target> = Vec::new();
        for t in item.targets.iter().flatten() {
            if !seen.contains(t) {
                seen.push(*t);
            }
        }
        return seen.len() as u32;
    }
    let spell = &of.face.spell;
    let all_defs = spell.targets.iter().chain(spell.modes.iter().flat_map(|m| m.targets.iter()));
    let mut all_possible: Vec<Target> = Vec::new();
    let mut any_def = false;
    for def in all_defs {
        any_def = true;
        let (players, objs) = possible_targets(game, of.seat, def, Some(of.card));
        for p in players {
            let t = Target::Player(p);
            if !all_possible.contains(&t) {
                all_possible.push(t);
            }
        }
        for o in objs {
            let t = Target::Obj(o);
            if !all_possible.contains(&t) {
                all_possible.push(t);
            }
        }
    }
    if !any_def {
        return 0;
    }
    let max = spell.targets.iter().map(|t| target_counts(t).1).max();
    match max {
        Some(m) => all_possible.len().min(m) as u32,
        None => all_possible.len() as u32,
    }
}
