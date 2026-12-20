//! Imprisoned in the Moon: "Enchant creature, land, or planeswalker. Enchanted permanent is a colorless land with
//! '{T}: Add {C}' and loses all other card types and abilities."

use super::*;
use crate::card::{AbilityDef, CardType};

/// `SubTypeSet.BasicLandType` and `SubTypeSet.NonBasicLandType` (TitleCase, matching `hiveheart_shaman.rs`).
const LAND_TYPES: [&str; 17] = [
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

pub const HANDLERS: &[Handler] = &[Handler::continuous(
    "ImprisonedInTheMoon.ImprisonedInTheMoonEffect",
    is_enchanted,
    Layer::SetCardTypes(land_only),
)
.and_layers(&[
    Layer::SetSubTypes(land_subtypes_only),
    Layer::Color(colorless),
    Layer::LoseAllAbilities,
    Layer::Ability(colorless_mana),
])];

fn is_enchanted(game: &Game, cx: &StaticCx, id: ObjId) -> bool {
    game.attached(cx.source) == Some(id)
}

fn land_only(_: &Game, _: &StaticCx, _: ObjId) -> Option<Vec<CardType>> {
    Some(vec![CardType::Land])
}

fn land_subtypes_only(game: &Game, _: &StaticCx, id: ObjId) -> Option<Vec<String>> {
    let kept = game
        .obj(id)
        .def
        .subtypes
        .iter()
        .filter(|s| LAND_TYPES.contains(&s.as_str()))
        .cloned()
        .collect();
    Some(kept)
}

fn colorless(_: &Game, _: &StaticCx, _: ObjId) -> Option<(Vec<crate::card::Color>, bool)> {
    Some((Vec::new(), true))
}

fn colorless_mana(_: &Game, _: &StaticCx, _: ObjId) -> Vec<AbilityDef> {
    vec![AbilityDef::ColorlessManaAbility {
        effects: Vec::new(),
        cost: Vec::new(),
        no_tap: false,
        amount: 1,
        two_if_exiled: false,
        any_color_with: None,
        rule: "{T}: Add {C}.".into(),
    }]
}
