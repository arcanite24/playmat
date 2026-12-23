//! `MustAttackOpponentWithCreatureTargetEffect`: "target creature attacks target opponent this turn
//! if able." (Dulcet Sirens, Ravener)
//! Enforces that the targeted creature attacks this turn if able via `Require::MustAttack`.
//! Specific defending-player selection in multiplayer is not yet supported by `resolve_static`
//! (which only captures the first target group) or `Requirement`.

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::requirement(
    "MustAttackOpponentWithCreatureTargetEffect",
    applies,
    &[Require::MustAttack(always_true)],
)];

fn applies(game: &Game, cx: &StaticCx, id: ObjId) -> bool {
    game.obj(id).zone == Zone::Battlefield
        && cx
            .targets
            .iter()
            .any(|(t, zcc)| matches!(t, Target::Obj(o) if *o == id && game.obj(*o).zcc == *zcc))
}

fn always_true(_game: &Game, _cx: &StaticCx, _id: ObjId) -> bool {
    true
}
