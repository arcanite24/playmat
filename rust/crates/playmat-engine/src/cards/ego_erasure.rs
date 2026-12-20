//! Ego Erasure: "Changeling. Creatures target player controls get -2/+0 and lose all creature types until end of turn."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::continuous(
    "EgoErasure.EgoErasureEffect",
    affected,
    Layer::SetSubTypes(remove_creature_types),
)
.and_layers(&[Layer::ModifyPt(minus_two_zero)])
.on_start(snapshot_creatures)];

/// Snapshots the creatures controlled by the target player when Ego Erasure resolves.
fn snapshot_creatures(game: &mut Game, _d: &mut dyn Decider, cx: &StaticCx) -> Option<Vec<(Target, u32)>> {
    let Some(player) = cx.target_player(0) else { return Some(Vec::new()) };
    let out = game
        .battlefield
        .iter()
        .copied()
        .filter(|&id| game.obj(id).controller == player && game.has_type(id, CardType::Creature))
        .map(|id| (Target::Obj(id), game.obj(id).zcc))
        .collect();
    Some(out)
}

/// Applies only to the snapshotted permanents while they remain the same objects on the battlefield.
fn affected(game: &Game, cx: &StaticCx, id: ObjId) -> bool {
    let o = game.obj(id);
    o.zone == Zone::Battlefield && cx.targets.iter().any(|(t, z)| *t == Target::Obj(id) && *z == o.zcc)
}

/// Removes all creature subtypes while keeping non-creature subtypes (layer 4).
fn remove_creature_types(game: &Game, _cx: &StaticCx, id: ObjId) -> Option<Vec<String>> {
    let kept = game
        .obj(id)
        .def
        .subtypes
        .iter()
        .filter(|s| crate::card::NON_CREATURE_TYPES.contains(&s.as_str()))
        .cloned()
        .collect();
    Some(kept)
}

/// Gives -2/+0 until end of turn (layer 7c).
fn minus_two_zero(_: &Game, _: &StaticCx, _: ObjId) -> (i32, i32) {
    (-2, 0)
}
