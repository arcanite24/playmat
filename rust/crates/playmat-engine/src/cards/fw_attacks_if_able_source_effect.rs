//! `AttacksIfAbleSourceEffect(Duration.EndOfTurn[, eachCombat])` (Kookus): the source attacks this turn
//! (or each combat this turn when `eachCombat` is true or omitted) if able. The transpiler handles
//! `Duration.WhileOnBattlefield` natively.

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::requirement(
    "AttacksIfAbleSourceEffect",
    is_this,
    &[Require::MustAttack(must_attack)],
)
.on_start(capture_source)
.args(&["one_of:Duration.EndOfTurn", "bool"])];

/// Captures the source permanent and its zone-change count when the effect resolves.
fn capture_source(game: &mut Game, _d: &mut dyn Decider, cx: &StaticCx) -> Option<Vec<(Target, u32)>> {
    if game.obj(cx.source).zone != Zone::Battlefield {
        return Some(Vec::new());
    }
    let zcc = game.obj(cx.source).zcc;
    Some(vec![(Target::Obj(cx.source), zcc)])
}

/// Applies only while the source remains the same permanent on the battlefield.
fn is_this(game: &Game, cx: &StaticCx, id: ObjId) -> bool {
    game.obj(id).zone == Zone::Battlefield && cx.target_obj(game, 0) == Some(id)
}

/// Forces the source to attack each combat, or once this turn when `eachCombat` is false.
fn must_attack(game: &Game, cx: &StaticCx, id: ObjId) -> bool {
    let each_combat = cx.args.get(1).is_none_or(|a| a.trim() == "true");
    if each_combat {
        return true;
    }
    !game.attacked_this_turn.contains(&(id, game.obj(id).zcc))
}
