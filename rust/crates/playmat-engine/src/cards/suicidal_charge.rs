//! Suicidal Charge: "Sacrifice Suicidal Charge: Creatures your opponents control get -1/-1 until end of turn.
//! Those creatures attack this turn if able."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::requirement(
    "SuicidalCharge.SuicidalChargeEffect",
    applies,
    &[Require::MustAttack(must_attack)],
)];

fn applies(game: &Game, cx: &StaticCx, id: ObjId) -> bool {
    let o = game.obj(id);
    o.zone == Zone::Battlefield && cx.opponent(o.controller)
}

fn must_attack(_game: &Game, _cx: &StaticCx, _id: ObjId) -> bool {
    true
}
