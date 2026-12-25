//! Sauron, Dino Devotee: "Put a saurian counter on another target creature. It's a green Dinosaur with base power
//! and toughness 5/5 for as long as it has a saurian counter on it."

use super::*;
use crate::card::Color;

pub const HANDLERS: &[Handler] = &[Handler::continuous(
    "SauronDinoDevotee.SauronDinoDevoteeEffect",
    affects,
    Layer::SetSubTypes(dinosaur_only),
)
.and_layers(&[Layer::Color(green), Layer::SetPt(five_five)])
.lasting()];

fn affects(game: &Game, cx: &StaticCx, id: ObjId) -> bool {
    cx.target_obj(game, 0) == Some(id)
        && game.obj(id).zone == Zone::Battlefield
        && game.obj(id).counter("saurian") >= 1
}

fn dinosaur_only(game: &Game, _cx: &StaticCx, id: ObjId) -> Option<Vec<String>> {
    let mut kept: Vec<String> = game
        .obj(id)
        .def
        .subtypes
        .iter()
        .filter(|s| crate::card::NON_CREATURE_TYPES.contains(&s.as_str()))
        .cloned()
        .collect();
    if !kept.iter().any(|s| s == "Dinosaur") {
        kept.push("Dinosaur".into());
    }
    Some(kept)
}

fn green(_game: &Game, _cx: &StaticCx, _id: ObjId) -> Option<(Vec<Color>, bool)> {
    Some((vec![Color::G], true))
}

fn five_five(_game: &Game, _cx: &StaticCx, _id: ObjId) -> (i32, i32) {
    (5, 5)
}
