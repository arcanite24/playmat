//! Joint Assault: "Target creature gets +2/+2 until end of turn. If it's paired with a creature, that creature also
//! gets +2/+2 until end of turn."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::continuous(
    "JointAssault.JointAssaultBoostTargetEffect",
    in_snapshot,
    Layer::ModifyPt(boost),
)
.args(&["int", "int", "duration"])
.on_start(snapshot)];

/// Snapshots the targeted creature and, if it is paired via soulbond, its paired partner as the spell resolves.
fn snapshot(game: &mut Game, _d: &mut dyn Decider, cx: &StaticCx) -> Option<Vec<(Target, u32)>> {
    let Some(target) = cx.target_obj(game, 0) else { return Some(Vec::new()) };
    if game.obj(target).zone != Zone::Battlefield {
        return Some(Vec::new());
    }
    let mut out = vec![(Target::Obj(target), game.obj(target).zcc)];
    if let Some((paired, pzcc)) = game.obj(target).paired_with {
        if game.obj(paired).zone == Zone::Battlefield && game.obj(paired).zcc == pzcc {
            out.push((Target::Obj(paired), pzcc));
        }
    }
    Some(out)
}

/// Matches the snapshotted creatures while they remain the same battlefield objects.
fn in_snapshot(game: &Game, cx: &StaticCx, id: ObjId) -> bool {
    let zcc = game.obj(id).zcc;
    game.obj(id).zone == Zone::Battlefield && cx.targets.iter().any(|(t, z)| *t == Target::Obj(id) && *z == zcc)
}

/// Boosts by the constructor's (power, toughness) arguments in Layer 7c.
fn boost(_: &Game, cx: &StaticCx, _: ObjId) -> (i32, i32) {
    (cx.arg_int(0).unwrap_or(2), cx.arg_int(1).unwrap_or(2))
}
