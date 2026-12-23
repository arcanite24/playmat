//! Shields of Velis Vel: "Creatures target player controls get +0/+1 and gain all creature types until end of turn."

use super::gain_all_creature_types_attached_effect::CREATURE_TYPES;
use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::continuous(
        "ShieldsOfVelisVel.ShieldsOfVelisVelBoostEffect",
        affected,
        Layer::ModifyPt(modify_pt),
    )
    .on_start(snapshot),
    Handler::continuous(
        "ShieldsOfVelisVel.ShieldsOfVelisVelGainEffect",
        affected,
        Layer::Type(all_creature_types),
    )
    .on_start(snapshot),
];

fn snapshot(game: &mut Game, _d: &mut dyn Decider, cx: &StaticCx) -> Option<Vec<(Target, u32)>> {
    let Some(p) = cx.target_player(0) else {
        return Some(Vec::new());
    };
    let out = game
        .battlefield
        .iter()
        .copied()
        .filter(|&id| game.obj(id).controller == p && game.has_type(id, CardType::Creature))
        .map(|id| (Target::Obj(id), game.obj(id).zcc))
        .collect();
    Some(out)
}

fn affected(game: &Game, cx: &StaticCx, id: ObjId) -> bool {
    let o = game.obj(id);
    o.zone == Zone::Battlefield
        && cx
            .targets
            .iter()
            .any(|(t, zcc)| matches!(t, Target::Obj(obj) if *obj == id && o.zcc == *zcc))
}

fn modify_pt(_game: &Game, _cx: &StaticCx, _id: ObjId) -> (i32, i32) {
    (0, 1)
}

fn all_creature_types(_game: &Game, _cx: &StaticCx, _id: ObjId) -> Vec<String> {
    CREATURE_TYPES.iter().map(|s| s.to_string()).collect()
}
