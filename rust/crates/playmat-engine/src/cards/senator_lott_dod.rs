//! Senator Lott Dod: "Spells your opponents cast that target you cost {2} more to cast. Spells your opponents cast
//! that target a creature you control cost {1} more to cast."

use super::*;
use crate::card::ManaCost;

pub const HANDLERS: &[Handler] = &[
    Handler::cost(
        "SenatorLottDod.SenatorLottDodSpellsTargetingCreatureCostModificationEffect",
        CostKind::Increase,
        targets_your_creature,
        one_more,
    ),
    Handler::cost(
        "SenatorLottDod.SenatorLottDodSpellsTargetingYouCostModificationEffect",
        CostKind::Increase,
        targets_you,
        two_more,
    ),
];

fn compatible_creature(game: &Game, cx: &StaticCx, o: ObjId) -> bool {
    game.obj(o).zone == Zone::Battlefield && game.obj(o).controller == cx.controller && game.has_type(o, CardType::Creature)
}

fn targets_your_creature(game: &Game, cx: &StaticCx, of: &CostCx) -> bool {
    if of.ability.is_some() || !cx.opponent(of.seat) {
        return false;
    }
    if let Some(item) = game.stack.iter().rev().find(|i| i.card == of.card && i.ability.is_none()) {
        return item.targets.iter().flatten().any(|t| matches!(t, Target::Obj(o) if compatible_creature(game, cx, *o)));
    }
    let spell = &of.face.spell;
    let mut targets: Vec<TargetDef> = Vec::new();
    for k in 0..spell.modes.len().max(1) {
        targets.extend(spell.mode(k).1.iter().cloned());
    }
    let mut has_compat = false;
    for def in &targets {
        let (players, objs) = possible_targets(game, of.seat, def, Some(of.card));
        if players.iter().any(|_| true) {
            return false;
        }
        for o in objs {
            if compatible_creature(game, cx, o) {
                has_compat = true;
            } else {
                return false;
            }
        }
    }
    has_compat
}

fn targets_you(game: &Game, cx: &StaticCx, of: &CostCx) -> bool {
    if of.ability.is_some() || !cx.opponent(of.seat) {
        return false;
    }
    if let Some(item) = game.stack.iter().rev().find(|i| i.card == of.card && i.ability.is_none()) {
        return item.targets.iter().flatten().any(|t| *t == Target::Player(cx.controller));
    }
    let spell = &of.face.spell;
    let mut targets: Vec<TargetDef> = Vec::new();
    for k in 0..spell.modes.len().max(1) {
        targets.extend(spell.mode(k).1.iter().cloned());
    }
    let mut has_you = false;
    for def in &targets {
        let (players, objs) = possible_targets(game, of.seat, def, Some(of.card));
        if !objs.is_empty() {
            return false;
        }
        for p in players {
            if p == cx.controller {
                has_you = true;
            } else {
                return false;
            }
        }
    }
    has_you
}

fn one_more(_: &Game, _: &StaticCx, _: &CostCx, cost: &mut ManaCost) {
    cost.generic += 1;
}

fn two_more(_: &Game, _: &StaticCx, _: &CostCx, cost: &mut ManaCost) {
    cost.generic += 2;
}
