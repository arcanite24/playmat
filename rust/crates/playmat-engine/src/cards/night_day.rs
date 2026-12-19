//! Night // Day: Night: "Target creature gets -1/-1 until end of turn." Day: "Creatures target player controls get
//! +1/+1 until end of turn."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::continuous(
    "NightDay.DayEffect",
    in_affected_set,
    Layer::ModifyPt(plus_one),
)
.on_start(snapshot_creatures)];

/// Locks in the creatures controlled by the targeted player as Day resolves.
fn snapshot_creatures(game: &mut Game, _d: &mut dyn Decider, cx: &StaticCx) -> Option<Vec<(Target, u32)>> {
    let Some(player) = cx.target_player(0) else { return Some(Vec::new()) };
    let out = game
        .battlefield
        .iter()
        .copied()
        .filter(|&id| {
            let o = game.obj(id);
            o.zone == Zone::Battlefield && o.controller == player && game.has_type(id, CardType::Creature)
        })
        .map(|id| (Target::Obj(id), game.obj(id).zcc))
        .collect();
    Some(out)
}

/// Applies only to the creatures locked in when Day resolved while they remain those permanents.
fn in_affected_set(game: &Game, cx: &StaticCx, id: ObjId) -> bool {
    let zcc = game.obj(id).zcc;
    game.obj(id).zone == Zone::Battlefield
        && cx.targets.iter().any(|(t, z)| *t == Target::Obj(id) && *z == zcc)
}

fn plus_one(_game: &Game, _cx: &StaticCx, _id: ObjId) -> (i32, i32) {
    (1, 1)
}
