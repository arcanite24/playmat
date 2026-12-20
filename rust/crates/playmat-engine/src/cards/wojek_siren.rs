//! Wojek Siren: "Radiance: Target creature and each other creature that shares a color with it get +1/+1 until end of
//! turn."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::continuous(
    "WojekSiren.WojekSirenBoostEffect",
    boost_affects,
    Layer::ModifyPt(boost_pt),
)
.on_start(boost_init)];

/// Snapshots the targeted creature and every other creature sharing a color with it as the spell resolves.
fn boost_init(game: &mut Game, _d: &mut dyn Decider, cx: &StaticCx) -> Option<Vec<(Target, u32)>> {
    let Some(target) = cx.target_obj(game, 0) else { return Some(Vec::new()) };
    if game.obj(target).zone != Zone::Battlefield {
        return Some(Vec::new());
    }
    let colors = game.colors(target);
    let mut out = vec![(Target::Obj(target), game.obj(target).zcc)];
    for &p in game.battlefield.iter() {
        if p != target
            && game.has_type(p, CardType::Creature)
            && game.colors(p).iter().any(|c| colors.contains(c))
        {
            out.push((Target::Obj(p), game.obj(p).zcc));
        }
    }
    Some(out)
}

/// Matches snapshotted creatures while they remain the same objects on the battlefield.
fn boost_affects(game: &Game, cx: &StaticCx, id: ObjId) -> bool {
    let zcc = game.obj(id).zcc;
    game.obj(id).zone == Zone::Battlefield && cx.targets.iter().any(|(t, z)| *t == Target::Obj(id) && *z == zcc)
}

/// Grants +1/+1 in Layer 7c.
fn boost_pt(_: &Game, _: &StaticCx, _: ObjId) -> (i32, i32) {
    (1, 1)
}
