//! Blaze of Glory makes its target block every attacking creature if able.

use super::*;

pub const HANDLERS: &[Handler] =
    &[Handler::requirement("BlazeOfGlory.BlazeOfGloryRequirementEffect", applies, &[Require::MustBlock(must_block)])];

fn applies(game: &Game, cx: &StaticCx, id: ObjId) -> bool {
    cx.target_obj(game, 0) == Some(id) && game.obj(id).zone == Zone::Battlefield
}

fn must_block(_game: &Game, _cx: &StaticCx, _blocker: ObjId, _attacker: ObjId) -> bool {
    true
}
