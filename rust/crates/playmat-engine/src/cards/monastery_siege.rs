//! Monastery Siege: "As Monastery Siege enters, choose Khans or Dragons. Khans: At the beginning of your draw step,
//! draw an additional card, then discard a card. Dragons: Spells your opponents cast that target you or a permanent
//! you control cost {2} more to cast."

use super::*;
use crate::card::ManaCost;

pub const HANDLERS: &[Handler] = &[Handler::cost(
    "MonasterySiege.MonasterySiegeCostIncreaseEffect",
    CostKind::Increase,
    applies,
    two_more,
)];

/// `isTargetCompatible`: you or a permanent you control.
fn compatible(game: &Game, cx: &StaticCx, t: Target) -> bool {
    match t {
        Target::Player(p) => p == cx.controller,
        Target::Obj(o) => game.obj(o).zone == Zone::Battlefield && game.obj(o).controller == cx.controller,
    }
}

/// An opponent's spell that targets you or a permanent you control; while checking what's playable, applies only when
/// every possible target is compatible and at least one exists (so it could not target elsewhere to avoid the tax).
fn applies(game: &Game, cx: &StaticCx, of: &CostCx) -> bool {
    if of.ability.is_some() || !cx.opponent(of.seat) {
        return false;
    }
    if let Some(item) = game.stack.iter().rev().find(|i| i.card == of.card && i.ability.is_none()) {
        return item.targets.iter().flatten().any(|t| compatible(game, cx, *t));
    }
    let spell = &of.face.spell;
    let mut targets: Vec<TargetDef> = Vec::new();
    for k in 0..spell.modes.len().max(1) {
        targets.extend(spell.mode(k).1.iter().cloned());
    }
    let mut all: Vec<Target> = Vec::new();
    for def in &targets {
        let (players, objs) = possible_targets(game, of.seat, def, Some(of.card));
        for p in players {
            let t = Target::Player(p);
            if !all.contains(&t) {
                all.push(t);
            }
        }
        for o in objs {
            let t = Target::Obj(o);
            if !all.contains(&t) {
                all.push(t);
            }
        }
    }
    !all.iter().any(|t| !compatible(game, cx, *t)) && all.iter().any(|t| compatible(game, cx, *t))
}

fn two_more(_: &Game, _: &StaticCx, _: &CostCx, cost: &mut ManaCost) {
    cost.generic += 2;
}
