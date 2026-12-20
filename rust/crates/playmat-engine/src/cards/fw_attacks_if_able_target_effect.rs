//! AttacksIfAbleTargetEffect: target creature(s) attack each combat (or this turn) if able, optionally targeting
//! this effect's controller (`TargetController.YOU`).
//! Single-arg `Duration.EndOfTurn` and `Duration.EndOfCombat` calls are handled by `transpile.py` directly.

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::requirement(
    "AttacksIfAbleTargetEffect",
    applies,
    &[
        Require::MustAttack(must_attack_any),
        Require::MustAttackPlayer(must_attack_player),
    ],
)
.args(&[
    "one_of:Duration.EndOfTurn|Duration.UntilYourNextTurn",
    "one_of:TargetController.YOU|TargetController.ANY",
])];

fn applies(game: &Game, cx: &StaticCx, id: ObjId) -> bool {
    game.obj(id).zone == Zone::Battlefield
        && cx
            .targets
            .iter()
            .any(|(t, zcc)| matches!(t, Target::Obj(o) if *o == id && game.obj(*o).zcc == *zcc))
}

fn must_attack_you(cx: &StaticCx) -> bool {
    cx.args.get(1).is_some_and(|a| a.trim() == "TargetController.YOU")
}

fn must_attack_any(_game: &Game, cx: &StaticCx, _id: ObjId) -> bool {
    !must_attack_you(cx)
}

fn must_attack_player(_game: &Game, cx: &StaticCx, _id: ObjId) -> Option<Seat> {
    must_attack_you(cx).then_some(cx.controller)
}
