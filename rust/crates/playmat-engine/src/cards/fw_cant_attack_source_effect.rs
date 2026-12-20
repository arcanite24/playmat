//! `CantAttackSourceEffect(duration)`: the source permanent cannot attack (Johan uses `Duration.EndOfCombat`).
//! `Duration.WhileOnBattlefield` is handled natively in `transpile.py`.

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::restriction(
    "CantAttackSourceEffect",
    applies,
    &[Restrict::CantAttack(no_attack)],
)
.args(&["one_of:Duration.EndOfCombat|Duration.EndOfTurn"])
.on_start(start)];

/// Locks in the source permanent and its zone-change count when resolved so flickering ends the restriction.
fn start(game: &mut Game, _d: &mut dyn Decider, cx: &StaticCx) -> Option<Vec<(Target, u32)>> {
    let o = game.obj(cx.source);
    if o.zone != Zone::Battlefield {
        return Some(Vec::new());
    }
    Some(vec![(Target::Obj(cx.source), o.zcc)])
}

fn applies(game: &Game, cx: &StaticCx, permanent: ObjId) -> bool {
    cx.target_obj(game, 0) == Some(permanent)
}

fn no_attack(_: &Game, _: &StaticCx, _: ObjId) -> bool {
    true
}
