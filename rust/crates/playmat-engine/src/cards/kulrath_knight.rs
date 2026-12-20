//! Kulrath Knight: "Flying. Wither. Creatures your opponents control with counters on them can't attack or block."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::restriction(
    "KulrathKnight.KulrathKnightRestrictionEffect",
    applies,
    &[Restrict::CantAttack(always), Restrict::CantBlock(always_block)],
)];

fn applies(game: &Game, cx: &StaticCx, id: ObjId) -> bool {
    let o = game.obj(id);
    cx.opponent(o.controller) && game.has_type(id, CardType::Creature) && o.counters.iter().any(|(_, n)| *n > 0)
}

fn always(_: &Game, _: &StaticCx, _: ObjId) -> bool {
    true
}

fn always_block(_: &Game, _: &StaticCx, _: ObjId, _: ObjId) -> bool {
    true
}
