//! Hoard-Smelter Dragon: "Flying. {3}{R}: Destroy target artifact. Hoard-Smelter Dragon gets +X/+0 until end of
//! turn, where X is that artifact's mana value."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::continuous(
    "HoardSmelterDragon.HoardSmelterEffect",
    is_recorded_source,
    Layer::ModifyPt(artifact_mv_boost),
)
.on_start(capture_mv)];

/// Captures the targeted artifact's mana value (using LKI if `DestroyTargetEffect` just moved it off the
/// battlefield) and locks the boost onto the current Hoard-Smelter Dragon permanent.
fn capture_mv(game: &mut Game, _d: &mut dyn Decider, cx: &StaticCx) -> Option<Vec<(Target, u32)>> {
    let mv = match cx.targets.first() {
        Some((Target::Obj(target), _)) => {
            let o = game.obj(*target);
            o.lki_def.as_deref().unwrap_or(&o.def).mana_value() as i32
        }
        _ => 0,
    };
    cx.set_left(game, mv);
    let src = cx.source;
    let o = game.obj(src);
    if o.zone == Zone::Battlefield {
        Some(vec![(Target::Obj(src), o.zcc)])
    } else {
        Some(Vec::new())
    }
}

fn is_recorded_source(game: &Game, cx: &StaticCx, id: ObjId) -> bool {
    cx.target_obj(game, 0) == Some(id) && game.obj(id).zone == Zone::Battlefield
}

fn artifact_mv_boost(game: &Game, cx: &StaticCx, _id: ObjId) -> (i32, i32) {
    (cx.left(game, 0), 0)
}
