//! Oko, Thief of Crowns: "+1: Target artifact or creature loses all abilities and becomes a green Elk creature with
//! base power and toughness 3/3."

use super::*;
use crate::card::Color;

pub const HANDLERS: &[Handler] = &[Handler::continuous(
    "OkoThiefOfCrowns.OkoThiefOfCrownsEffect",
    is_target,
    Layer::SetCardTypes(creature_only),
)
.and_layers(&[
    Layer::SetSubTypes(elk_only),
    Layer::Color(green_only),
    Layer::LoseAllAbilities,
    Layer::SetPt(three_three),
])
.lasting()];

/// Matches the targeted permanent for as long as it remains the same object on the battlefield.
fn is_target(game: &Game, cx: &StaticCx, id: ObjId) -> bool {
    cx.target_obj(game, 0) == Some(id) && game.obj(id).zone == Zone::Battlefield
}

/// Replaces all card types with Creature in Layer 4.
fn creature_only(_: &Game, _: &StaticCx, _: ObjId) -> Option<Vec<CardType>> {
    Some(vec![CardType::Creature])
}

/// Replaces all subtypes with Elk in Layer 4.
fn elk_only(_: &Game, _: &StaticCx, _: ObjId) -> Option<Vec<String>> {
    Some(vec!["Elk".into()])
}

/// Replaces colors with green in Layer 5.
fn green_only(_: &Game, _: &StaticCx, _: ObjId) -> Option<(Vec<Color>, bool)> {
    Some((vec![Color::G], true))
}

/// Sets base power and toughness to 3/3 in Layer 7b.
fn three_three(_: &Game, _: &StaticCx, _: ObjId) -> (i32, i32) {
    (3, 3)
}
