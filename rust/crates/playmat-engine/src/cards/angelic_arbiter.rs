//! Angelic Arbiter: "Flying. Each opponent who cast a spell this turn can't attack with creatures.
//! Each opponent who attacked with a creature this turn can't cast spells."

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::restriction(
        "AngelicArbiter.AngelicArbiterCantAttackTargetEffect",
        applies_cant_attack,
        &[Restrict::CantAttack(always_true)],
    )
    .args(&["while_on_battlefield"]),
    Handler::rule("AngelicArbiter.AngelicArbiterEffect2", Rule::CantCast(cant_cast)),
];

fn applies_cant_attack(game: &Game, cx: &StaticCx, id: ObjId) -> bool {
    let ctrl = game.obj(id).controller;
    cx.opponent(ctrl) && game.active == Some(ctrl) && game.player(ctrl).spells_cast > 0
}

fn always_true(_game: &Game, _cx: &StaticCx, _id: ObjId) -> bool {
    true
}

fn cant_cast(game: &Game, cx: &StaticCx, seat: Seat, _id: ObjId, _face: &crate::card::CardDef) -> bool {
    cx.opponent(seat) && game.active == Some(seat) && game.player(seat).attackers_this_turn > 0
}
