//! Esior, Wardwing Familiar: "Flying. Spells your opponents cast that target one or more commanders you control
//! cost {3} more to cast. Partner"

use super::*;
use crate::card::ManaCost;

pub const HANDLERS: &[Handler] = &[Handler::cost(
    "EsiorWardwingFamiliar.EsiorWardwingFamiliarEffect",
    CostKind::Increase,
    applies,
    three_more,
)];

/// A commander permanent you control
fn compatible(game: &Game, cx: &StaticCx, o: ObjId) -> bool {
    game.obj(o).zone == Zone::Battlefield && game.obj(o).controller == cx.controller && game.obj(o).is_commander
}

/// An opponent's spell that targets one or more commanders you control; while checking what's playable, applies only
/// when every possible permanent target is a commander you control and at least one exists.
fn applies(game: &Game, cx: &StaticCx, of: &CostCx) -> bool {
    if of.ability.is_some() || !cx.opponent(of.seat) {
        return false;
    }
    if let Some(item) = game.stack.iter().rev().find(|i| i.card == of.card && i.ability.is_none()) {
        return item.targets.iter().flatten().any(|t| matches!(t, Target::Obj(o) if compatible(game, cx, *o)));
    }
    let spell = &of.face.spell;
    let mut targets: Vec<TargetDef> = Vec::new();
    for k in 0..spell.modes.len().max(1) {
        targets.extend(spell.mode(k).1.iter().cloned());
    }
    let mut all: Vec<ObjId> = Vec::new();
    for def in &targets {
        let (_, objs) = possible_targets(game, of.seat, def, Some(of.card));
        for o in objs {
            if !all.contains(&o) {
                all.push(o);
            }
        }
    }
    let permanents: Vec<ObjId> = all.into_iter().filter(|o| game.obj(*o).zone == Zone::Battlefield).collect();
    !permanents.iter().any(|o| !compatible(game, cx, *o)) && permanents.iter().any(|o| compatible(game, cx, *o))
}

fn three_more(_: &Game, _: &StaticCx, _: &CostCx, cost: &mut ManaCost) {
    cost.generic += 3;
}
