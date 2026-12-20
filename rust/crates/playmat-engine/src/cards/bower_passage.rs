//! Bower Passage: "Creatures with flying can't block creatures you control."

use super::*;

pub const HANDLERS: &[Handler] =
    &[Handler::restriction("BowerPassage.BowerPassageEffect", always, &[Restrict::CantBlock(cant_block)])];

fn always(_game: &Game, _cx: &StaticCx, _id: ObjId) -> bool {
    true
}

/// Creatures with flying can't block creatures you control
fn cant_block(game: &Game, cx: &StaticCx, blocker: ObjId, attacker: ObjId) -> bool {
    game.obj(attacker).controller == cx.controller && game.has_ability(blocker, &AbilityDef::FlyingAbility)
}
