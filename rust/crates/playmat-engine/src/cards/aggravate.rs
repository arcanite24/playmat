//! Aggravate: "Aggravate deals 1 damage to each creature target player controls. Each creature dealt damage this way
//! attacks this turn if able."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::requirement(
    "Aggravate.AggravateRequirementEffect",
    applies,
    &[Require::MustAttack(must_attack)],
)];

/// Matches creatures dealt damage by this spell this turn (`DamagedByWatcher`).
fn applies(game: &Game, cx: &StaticCx, id: ObjId) -> bool {
    let zcc = game.obj(id).zcc;
    game.obj(id).zone == Zone::Battlefield
        && game.damaged_by_source.iter().any(|&(src, o, z)| src == cx.source && o == id && z == zcc)
}

fn must_attack(_game: &Game, _cx: &StaticCx, _id: ObjId) -> bool {
    true
}
