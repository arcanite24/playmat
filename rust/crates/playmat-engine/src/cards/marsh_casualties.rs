//! Marsh Casualties: "Kicker {3}. Creatures target player controls get -1/-1 until end of turn. If this spell
//! was kicked, those creatures get -2/-2 until end of turn instead."

use super::*;

pub const HANDLERS: &[Handler] =
    &[Handler::continuous("MarshCasualties.MarshCasualtiesEffect", affects, Layer::ModifyPt(modify_pt))
        .args(&["int", "int"])
        .on_start(capture_creatures)];

fn capture_creatures(game: &mut Game, _d: &mut dyn Decider, cx: &StaticCx) -> Option<Vec<(Target, u32)>> {
    let Some(p) = cx.target_player(0) else {
        return Some(Vec::new());
    };
    let targets: Vec<(Target, u32)> = game
        .battlefield
        .iter()
        .copied()
        .filter(|&id| game.obj(id).controller == p && game.has_type(id, CardType::Creature))
        .map(|id| (Target::Obj(id), game.obj(id).zcc))
        .collect();
    Some(targets)
}

fn affects(game: &Game, cx: &StaticCx, id: ObjId) -> bool {
    game.obj(id).zone == Zone::Battlefield
        && cx.targets.iter().any(|&(t, z)| t == Target::Obj(id) && game.obj(id).zcc == z)
}

fn modify_pt(_game: &Game, cx: &StaticCx, _id: ObjId) -> (i32, i32) {
    (cx.arg_int(0).unwrap_or(-1), cx.arg_int(1).unwrap_or(-1))
}
