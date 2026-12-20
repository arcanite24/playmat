//! Lithoform Blight: "Enchant land. When Lithoform Blight enters, draw a card. Enchanted land loses all land types and
//! abilities and has '{T}: Add {C}' and '{T}, Pay 1 life: Add one mana of any color.'"

use super::*;
use crate::card::{AbilityDef, CostDef};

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

pub const HANDLERS: &[Handler] = &[Handler::continuous(
    "LithoformBlight.ChangeLandAttachedEffect",
    is_enchanted,
    Layer::SetSubTypes(remove_land_types),
)
.and_layers(&[Layer::LoseAllAbilities, Layer::Ability(mana_abilities)])];

/// Matches the land Lithoform Blight is attached to while on the battlefield.
fn is_enchanted(game: &Game, cx: &StaticCx, id: ObjId) -> bool {
    game.obj(cx.source).zone == Zone::Battlefield
        && game.obj(id).zone == Zone::Battlefield
        && game.attached(cx.source) == Some(id)
}

/// Removes all land subtypes while preserving any non-land subtypes (layer 4).
fn remove_land_types(game: &Game, _cx: &StaticCx, id: ObjId) -> Option<Vec<String>> {
    let kept = game
        .obj(id)
        .def
        .subtypes
        .iter()
        .filter(|s| !LAND_SUBTYPES.contains(&s.as_str()))
        .cloned()
        .collect();
    Some(kept)
}

/// Grants "{T}: Add {C}." and "{T}, Pay 1 life: Add one mana of any color." at the same timestamp as
/// `Layer::LoseAllAbilities` so they are not removed.
fn mana_abilities(_: &Game, _: &StaticCx, _: ObjId) -> Vec<AbilityDef> {
    vec![
        AbilityDef::ColorlessManaAbility {
            effects: Vec::new(),
            cost: Vec::new(),
            no_tap: false,
            amount: 1,
            two_if_exiled: false,
            any_color_with: None,
            rule: "{T}: Add {C}.".into(),
        },
        AbilityDef::AnyColorManaAbility {
            amount: 1,
            effects: Vec::new(),
            cost: vec![CostDef::PayLifeCost { amount: 1 }],
            no_tap: false,
            rule: "{T}, Pay 1 life: Add one mana of any color.".into(),
        },
    ]
}
