//! Grand Master of Flowers: "As long as Grand Master of Flowers has seven or more loyalty counters on him, he's a
//! 7/7 Dragon God creature with flying and indestructible."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::continuous(
    "GrandMasterOfFlowers.GrandMasterOfFlowersEffect",
    is_dragon_god,
    Layer::SetCardTypes(set_card_types),
)
.and_layers(&[Layer::SetSubTypes(set_subtypes), Layer::Ability(abilities), Layer::SetPt(set_pt)])];

/// Applies only to Grand Master of Flowers on the battlefield with seven or more loyalty counters.
fn is_dragon_god(game: &Game, cx: &StaticCx, id: ObjId) -> bool {
    id == cx.source && game.obj(id).zone == Zone::Battlefield && game.obj(id).counter("loyalty") >= 7
}

/// Replaces all card types with Creature (layer 4).
fn set_card_types(_game: &Game, _cx: &StaticCx, _id: ObjId) -> Option<Vec<CardType>> {
    Some(vec![CardType::Creature])
}

/// Replaces all subtypes with Dragon God (layer 4).
fn set_subtypes(_game: &Game, _cx: &StaticCx, _id: ObjId) -> Option<Vec<String>> {
    Some(vec!["Dragon".into(), "God".into()])
}

/// Grants flying and indestructible (layer 6).
fn abilities(_game: &Game, _cx: &StaticCx, _id: ObjId) -> Vec<AbilityDef> {
    vec![AbilityDef::FlyingAbility, AbilityDef::IndestructibleAbility]
}

/// Sets base power and toughness to 7/7 (layer 7b).
fn set_pt(_game: &Game, _cx: &StaticCx, _id: ObjId) -> (i32, i32) {
    (7, 7)
}
