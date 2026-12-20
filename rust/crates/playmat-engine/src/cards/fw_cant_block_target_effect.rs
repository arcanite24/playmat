//! `CantBlockTargetEffect(Duration.WhileControlled)`: "target creature can't block for as long as you control {this}."
//! `Duration.EndOfTurn` is handled in `transpile.py`. This covers `Duration.WhileControlled` (There and Back Again).

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::restriction(
    "CantBlockTargetEffect",
    applies,
    &[Restrict::CantBlock(always_true)],
)
.args(&["one_of:Duration.WhileControlled"])
.on_start(point)
.lasting()];

/// Keeps the targeted objects with their current zone-change counts, followed by the source permanent to track
/// whether its controller still controls that same permanent.
fn point(game: &mut Game, _d: &mut dyn Decider, cx: &StaticCx) -> Option<Vec<(Target, u32)>> {
    let mut out: Vec<(Target, u32)> = cx.targets.to_vec();
    out.push((Target::Obj(cx.source), game.obj(cx.source).zcc));
    Some(out)
}

fn applies(game: &Game, cx: &StaticCx, id: ObjId) -> bool {
    let Some((Target::Obj(src), src_zcc)) = cx.targets.last() else {
        return false;
    };
    let src_obj = game.obj(*src);
    if src_obj.zone != Zone::Battlefield
        || src_obj.zcc != *src_zcc
        || src_obj.controller != cx.controller
    {
        return false;
    }
    cx.targets[..cx.targets.len() - 1].iter().any(|(t, zcc)| match t {
        Target::Obj(o) => *o == id && game.obj(*o).zcc == *zcc,
        Target::Player(_) => false,
    })
}

fn always_true(_game: &Game, _cx: &StaticCx, _blocker: ObjId, _attacker: ObjId) -> bool {
    true
}
