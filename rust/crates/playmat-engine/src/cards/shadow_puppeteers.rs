//! Shadow Puppeteers: "Whenever a creature you control with flying attacks, you may have it become a red Dragon
//! with base power and toughness 4/4 in addition to its other colors and types until end of turn."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::continuous(
    "ShadowPuppeteers.ShadowPuppeteersContinousEffect",
    affects,
    Layer::Type(add_dragon),
)
.and_layers(&[Layer::Color(add_red), Layer::SetPt(set_pt)])];

/// Applies to the attacking creature targeted by the triggered ability.
fn affects(game: &Game, cx: &StaticCx, id: ObjId) -> bool {
    cx.target_obj(game, 0) == Some(id) && game.obj(id).zone == Zone::Battlefield
}

/// Adds the Dragon subtype (layer 4).
fn add_dragon(_game: &Game, _cx: &StaticCx, _id: ObjId) -> Vec<String> {
    vec!["Dragon".into()]
}

/// Adds red in addition to its other colors (layer 5).
fn add_red(_game: &Game, _cx: &StaticCx, _id: ObjId) -> Option<(Vec<Color>, bool)> {
    Some((vec![Color::R], false))
}

/// Sets base power and toughness to 4/4 (layer 7b).
fn set_pt(_game: &Game, _cx: &StaticCx, _id: ObjId) -> (i32, i32) {
    (4, 4)
}
