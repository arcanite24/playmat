//! Grappling Hook: "Whenever equipped creature attacks, you may have target creature block it this turn if able."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::requirement(
    "GrapplingHook.GrapplingHookEffect",
    applies,
    &[Require::MustBlock(must_block)],
)];

fn applies(game: &Game, cx: &StaticCx, id: ObjId) -> bool {
    game.obj(id).zone == Zone::Battlefield && cx.target_obj(game, 0) == Some(id)
}

fn must_block(game: &Game, cx: &StaticCx, _blocker: ObjId, attacker: ObjId) -> bool {
    let eq = game.obj(cx.source);
    eq.zone == Zone::Battlefield
        && eq.attached_to.is_some_and(|(to, zcc)| to == attacker && game.obj(attacker).zcc == zcc)
}
