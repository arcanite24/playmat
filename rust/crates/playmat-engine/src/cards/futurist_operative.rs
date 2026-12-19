//! Futurist Operative: "As long as Futurist Operative is tapped, it's a Human Citizen with base power and toughness
//! 1/1 and can't be blocked. {2}{U}: Untap Futurist Operative."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::continuous(
    "FuturistOperative.FuturistOperativeEffect",
    while_tapped,
    Layer::SetSubTypes(human_citizen),
)
.and_layers(&[Layer::SetPt(one_one)])];

fn while_tapped(game: &Game, cx: &StaticCx, id: ObjId) -> bool {
    let o = game.obj(id);
    id == cx.source && o.zone == Zone::Battlefield && o.tapped
}

fn human_citizen(_: &Game, _: &StaticCx, _: ObjId) -> Option<Vec<String>> {
    Some(vec!["Human".into(), "Citizen".into()])
}

fn one_one(_: &Game, _: &StaticCx, _: ObjId) -> (i32, i32) {
    (1, 1)
}
