//! CowardsCantBlockWarriorsEffect: "Cowards can't block Warriors."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::restriction(
    "CowardsCantBlockWarriorsEffect",
    applies,
    &[Restrict::CantBlock(cant_block)],
)];

fn applies(_: &Game, _: &StaticCx, _: ObjId) -> bool {
    true
}

fn cant_block(game: &Game, _: &StaticCx, blocker: ObjId, attacker: ObjId) -> bool {
    game.has_subtype(attacker, "Warrior") && game.has_subtype(blocker, "Coward")
}
