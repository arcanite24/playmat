//! Sigil Blessing: "Until end of turn, target creature you control gets +3/+3 and other creatures you control get
//! +1/+1."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::continuous(
    "SigilBlessing.SigilBlessingBoostControlledEffect",
    in_snapshot,
    Layer::ModifyPt(boost),
)
.on_start(snapshot)];

/// Snapshots all creatures you control on resolution and records the targeted creature in `static_amounts`.
fn snapshot(game: &mut Game, _d: &mut dyn Decider, cx: &StaticCx) -> Option<Vec<(Target, u32)>> {
    let encoded_target = cx.target_obj(game, 0).map_or(0, |o| o.0 as i32 + 1);
    cx.set_left(game, encoded_target);
    let mut out = Vec::new();
    for &o_id in game.battlefield.iter() {
        let o = game.obj(o_id);
        if !o.phased_out && o.controller == cx.controller && game.has_type(o_id, CardType::Creature) {
            out.push((Target::Obj(o_id), o.zcc));
        }
    }
    Some(out)
}

/// Applies only to the creatures snapshotted when Sigil Blessing resolved that remain the same permanent.
fn in_snapshot(game: &Game, cx: &StaticCx, id: ObjId) -> bool {
    game.obj(id).zone == Zone::Battlefield
        && cx.targets.iter().any(|(t, z)| *t == Target::Obj(id) && game.obj(id).zcc == *z)
}

/// Grants +3/+3 to the targeted creature and +1/+1 to all other snapshotted creatures.
fn boost(game: &Game, cx: &StaticCx, id: ObjId) -> (i32, i32) {
    if cx.left(game, 0) == id.0 as i32 + 1 {
        (3, 3)
    } else {
        (1, 1)
    }
}
