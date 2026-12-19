//! Circle of the Moon Druid: "Bear Form: As long as it's your turn, Circle of the Moon Druid is a Bear with base power
//! and toughness 4/2."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::continuous(
    "CircleOfTheMoonDruid.CircleOfTheMoonDruidBearEffect",
    is_source_on_your_turn,
    Layer::SetSubTypes(set_bear_subtype),
)
.and_layers(&[Layer::SetPt(set_pt)])];

/// Applies only to this permanent while it is on the battlefield during its controller's turn.
fn is_source_on_your_turn(game: &Game, cx: &StaticCx, id: ObjId) -> bool {
    id == cx.source
        && game.obj(id).zone == Zone::Battlefield
        && game.active == Some(cx.controller)
        && !game.abilities_lost_at(id).is_some_and(|at| cx.timestamp < at)
}

/// Replaces all creature subtypes with Bear while keeping non-creature subtypes (`removeAllCreatureTypes` + `BEAR`).
fn set_bear_subtype(game: &Game, _cx: &StaticCx, id: ObjId) -> Option<Vec<String>> {
    let mut out: Vec<String> = game
        .obj(id)
        .def
        .subtypes
        .iter()
        .filter(|s| crate::card::NON_CREATURE_TYPES.contains(&s.as_str()))
        .cloned()
        .collect();
    if !out.iter().any(|s| s == "Bear") {
        out.push("Bear".into());
    }
    Some(out)
}

/// Base power and toughness 4/2 (layer 7b).
fn set_pt(_game: &Game, _cx: &StaticCx, _id: ObjId) -> (i32, i32) {
    (4, 2)
}
