//! Ruthless Invasion: "Nonartifact creatures can't block this turn."

use super::*;

pub const HANDLERS: &[Handler] =
    &[Handler::restriction("RuthlessInvasion.RuthlessInvasionEffect", applies, &[Restrict::CantBlock(always)])];

fn applies(game: &Game, _cx: &StaticCx, blocker: ObjId) -> bool {
    game.obj(blocker).zone == Zone::Battlefield
        && game.has_type(blocker, CardType::Creature)
        && !game.has_type(blocker, CardType::Artifact)
}

fn always(_: &Game, _: &StaticCx, _: ObjId, _: ObjId) -> bool {
    true
}
