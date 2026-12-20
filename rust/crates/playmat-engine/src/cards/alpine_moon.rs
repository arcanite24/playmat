//! Alpine Moon: "As Alpine Moon enters, choose a nonbasic land card name. Lands your opponents control with the
//! chosen name lose all land types and abilities, and they gain '{T}: Add one mana of any color.'"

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

pub const HANDLERS: &[Handler] = &[Handler::continuous(
    "AlpineMoon.AlpineMoonEffect",
    is_affected,
    Layer::SetSubTypes(remove_land_types),
)
.and_layers(&[Layer::LoseAllAbilities, Layer::Ability(any_color_mana)])];

/// Matches nonbasic lands controlled by opponents with the name chosen for Alpine Moon.
fn is_affected(game: &Game, cx: &StaticCx, id: ObjId) -> bool {
    let o = game.obj(id);
    if o.zone != Zone::Battlefield || o.controller == cx.controller {
        return false;
    }
    let Some(name) = game.obj(cx.source).chosen_name.as_deref().filter(|n| !n.is_empty()) else {
        return false;
    };
    o.name() == name
        && !o.def.supertypes.iter().any(|s| s == "BASIC")
        && game.has_type(id, CardType::Land)
}

/// Removes all land subtypes while preserving any non-land subtypes (layer 4).
fn remove_land_types(game: &Game, _cx: &StaticCx, id: ObjId) -> Option<Vec<String>> {
    let out: Vec<String> = game
        .obj(id)
        .def
        .subtypes
        .iter()
        .filter(|s| !LAND_SUBTYPES.contains(&s.as_str()))
        .cloned()
        .collect();
    Some(out)
}

/// Grants "{T}: Add one mana of any color." (layer 6).
fn any_color_mana(_game: &Game, _cx: &StaticCx, _id: ObjId) -> Vec<AbilityDef> {
    vec![AbilityDef::AnyColorManaAbility {
        amount: 1,
        effects: Vec::new(),
        cost: Vec::new(),
        no_tap: false,
        rule: "{T}: Add one mana of any color.".into(),
    }]
}
