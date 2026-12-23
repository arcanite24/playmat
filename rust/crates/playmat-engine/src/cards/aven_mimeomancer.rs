//! Aven Mimeomancer: "Flying. At the beginning of your upkeep, you may put a feather counter on target creature. If
//! you do, that creature has base power and toughness 3/1 and has flying for as long as it has a feather counter on
//! it."

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::continuous("AvenMimeomancer.AvenEffect", has_feather, Layer::SetPt(three_one)).lasting(),
    Handler::continuous("AvenMimeomancer.AvenEffect2", has_feather, Layer::Ability(flying)).lasting(),
];

fn has_feather(game: &Game, cx: &StaticCx, id: ObjId) -> bool {
    cx.target_obj(game, 0) == Some(id)
        && game.obj(id).zone == Zone::Battlefield
        && game.obj(id).counter("feather") >= 1
}

fn three_one(_game: &Game, _cx: &StaticCx, _id: ObjId) -> (i32, i32) {
    (3, 1)
}

fn flying(_game: &Game, _cx: &StaticCx, _id: ObjId) -> Vec<AbilityDef> {
    vec![AbilityDef::FlyingAbility]
}
