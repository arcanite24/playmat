//! Halsin, Emerald Archdruid: "{1}: Until end of turn, target token you control becomes a green Bear creature with
//! base power and toughness 4/4 in addition to its other colors and types. Choose a Background"

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::continuous(
    "HalsinEmeraldArchdruid.HalsinEmeraldArchdruidEffect",
    is_target,
    Layer::CardType(add_creature),
)
.and_layers(&[
    Layer::Type(add_bear),
    Layer::Color(add_green),
    Layer::SetPt(set_4_4),
])];

/// Matches the targeted permanent while it remains on the battlefield.
fn is_target(game: &Game, cx: &StaticCx, id: ObjId) -> bool {
    game.obj(id).zone == Zone::Battlefield && cx.target_obj(game, 0) == Some(id)
}

/// Adds the Creature card type (layer 4).
fn add_creature(_game: &Game, _cx: &StaticCx, _id: ObjId) -> Vec<CardType> {
    vec![CardType::Creature]
}

/// Adds the Bear subtype (layer 4).
fn add_bear(_game: &Game, _cx: &StaticCx, _id: ObjId) -> Vec<String> {
    vec!["Bear".into()]
}

/// Adds green in addition to its other colors (layer 5).
fn add_green(_game: &Game, _cx: &StaticCx, _id: ObjId) -> Option<(Vec<Color>, bool)> {
    Some((vec![Color::G], false))
}

/// Sets base power and toughness to 4/4 (layer 7b).
fn set_4_4(_game: &Game, _cx: &StaticCx, _id: ObjId) -> (i32, i32) {
    (4, 4)
}
