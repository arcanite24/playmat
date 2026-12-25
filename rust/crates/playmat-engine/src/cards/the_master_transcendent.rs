//! The Master, Transcendent: "{T}: Put target creature card in a graveyard that was milled this turn onto the
//! battlefield under your control. It's a green Mutant with base power and toughness 3/3."

use super::*;
use crate::card::{Color, NON_CREATURE_TYPES};

const LAYERS: &[Layer] = &[
    Layer::Color(set_color),
    Layer::SetPt(set_pt),
];

pub const HANDLERS: &[Handler] = &[
    Handler::continuous("TheMasterTranscendent.TheMasterTranscendentContinuousEffect", affects, Layer::SetSubTypes(set_subtypes))
        .and_layers(LAYERS)
        .lasting(),
];

/// Affects the returned creature while it remains on the battlefield as that object.
fn affects(game: &Game, cx: &StaticCx, id: ObjId) -> bool {
    cx.target_obj(game, 0) == Some(id) && game.obj(id).zone == Zone::Battlefield
}

/// Replaces all creature subtypes with Mutant, preserving non-creature subtypes.
fn set_subtypes(game: &Game, _cx: &StaticCx, id: ObjId) -> Option<Vec<String>> {
    let mut out: Vec<String> = game
        .obj(id)
        .def
        .subtypes
        .iter()
        .filter(|s| NON_CREATURE_TYPES.contains(&s.as_str()))
        .cloned()
        .collect();
    if !out.iter().any(|s| s == "Mutant") {
        out.push("Mutant".to_string());
    }
    Some(out)
}

/// Sets color to green.
fn set_color(_game: &Game, _cx: &StaticCx, _id: ObjId) -> Option<(Vec<Color>, bool)> {
    Some((vec![Color::Green], true))
}

/// Sets base power and toughness to 3/3.
fn set_pt(_game: &Game, _cx: &StaticCx, _id: ObjId) -> (i32, i32) {
    (3, 3)
}
