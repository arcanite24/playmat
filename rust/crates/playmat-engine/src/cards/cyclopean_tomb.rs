//! Cyclopean Tomb: "That land is a Swamp for as long as it has a mire counter on it."

use super::*;

const LAND_SUBTYPES: &[&str] = &[
    "Forest",
    "Island",
    "Mountain",
    "Plains",
    "Swamp",
    "Cave",
    "Desert",
    "Gate",
    "Lair",
    "Locus",
    "Mine",
    "Planet",
    "Power-Plant",
    "Sphere",
    "Tower",
    "Town",
    "Urza's",
];

pub const HANDLERS: &[Handler] =
    &[Handler::continuous("CyclopeanTomb.BecomeSwampEffect", has_mire_counter, Layer::SetSubTypes(swamp)).lasting()];

fn has_mire_counter(game: &Game, cx: &StaticCx, id: ObjId) -> bool {
    cx.target_obj(game, 0) == Some(id) && game.obj(id).zone == Zone::Battlefield && game.obj(id).counter("mire") > 0
}

fn swamp(game: &Game, _cx: &StaticCx, id: ObjId) -> Option<Vec<String>> {
    let mut subtypes: Vec<String> = game
        .obj(id)
        .def
        .subtypes
        .iter()
        .filter(|subtype| !LAND_SUBTYPES.contains(&subtype.as_str()))
        .cloned()
        .collect();
    if !subtypes.iter().any(|subtype| subtype == "Swamp") {
        subtypes.push("Swamp".into());
    }
    Some(subtypes)
}
