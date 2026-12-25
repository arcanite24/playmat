//! Chimeric Staff: "{X}: Chimeric Staff becomes an X/X Construct artifact creature until end of turn."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::continuous(
    "ChimericStaff.ChimericStaffEffect",
    is_self,
    Layer::CardType(add_types),
)
.and_layers(&[Layer::SetSubTypes(set_construct), Layer::SetPt(set_xx)])
.on_start(record_x)];

fn record_x(game: &mut Game, _d: &mut dyn Decider, cx: &StaticCx) -> Option<Vec<(Target, u32)>> {
    let x = game.resolving_item.as_ref().map_or(0, |i| i.x);
    cx.set_left(game, x);
    let zcc = game.obj(cx.source).zcc;
    Some(vec![(Target::Obj(cx.source), zcc)])
}

fn is_self(game: &Game, cx: &StaticCx, id: ObjId) -> bool {
    cx.target_obj(game, 0) == Some(id) && game.obj(id).zone == Zone::Battlefield
}

fn add_types(_game: &Game, _cx: &StaticCx, _id: ObjId) -> Vec<CardType> {
    vec![CardType::Artifact, CardType::Creature]
}

fn set_construct(game: &Game, _cx: &StaticCx, id: ObjId) -> Option<Vec<String>> {
    let mut kept: Vec<String> = game
        .obj(id)
        .def
        .subtypes
        .iter()
        .filter(|s| crate::card::NON_CREATURE_TYPES.contains(&s.as_str()))
        .cloned()
        .collect();
    if !kept.iter().any(|s| s == "Construct") {
        kept.push("Construct".into());
    }
    Some(kept)
}

fn set_xx(game: &Game, cx: &StaticCx, _id: ObjId) -> (i32, i32) {
    let x = cx.left(game, 0);
    (x, x)
}
