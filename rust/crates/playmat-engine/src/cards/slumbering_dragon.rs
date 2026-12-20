//! Slumbering Dragon: "Flying. Slumbering Dragon can't attack or block unless it has five or more +1/+1 counters on it.
//! Whenever a creature attacks you or a planeswalker you control, put a +1/+1 counter on Slumbering Dragon."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::restriction(
    "SlumberingDragon.SlumberingDragonEffect",
    applies,
    &[Restrict::CantAttack(always_attack), Restrict::CantBlock(always_block)],
)];

fn applies(game: &Game, cx: &StaticCx, id: ObjId) -> bool {
    id == cx.source && game.obj(id).counter("+1/+1") < 5
}

fn always_attack(_: &Game, _: &StaticCx, _: ObjId) -> bool {
    true
}

fn always_block(_: &Game, _: &StaticCx, _: ObjId, _: ObjId) -> bool {
    true
}
