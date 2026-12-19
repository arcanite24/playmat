//! Glaciers: "At the beginning of your upkeep, sacrifice Glaciers unless you pay {W}{U}. All Mountains are Plains."

use super::*;

const LAND_TYPES: &[&str] = &[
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
    "Glaciers.GlaciersEffect",
    is_mountain_land,
    Layer::SetSubTypes(set_plains),
)
.and_layers(&[Layer::LoseAllAbilities, Layer::Ability(white_mana)])];

/// Matches lands that have the Mountain subtype before `SetSubTypes` replaces it, so Layer 4 and Layer 6 agree on
/// which permanents are affected.
fn is_mountain_land(game: &Game, cx: &StaticCx, id: ObjId) -> bool {
    let o = game.obj(id);
    if game.obj(cx.source).zone != Zone::Battlefield
        || o.zone != Zone::Battlefield
        || !game.has_type(id, CardType::Land)
    {
        return false;
    }
    o.def.subtypes.iter().any(|s| s == "Mountain")
        || game.added_subtypes(id).contains(&"Mountain")
        || crate::rules::cards::has_subtype(game, id, "Mountain")
}

/// Replaces all land subtypes with Plains (Layer 4).
fn set_plains(game: &Game, _cx: &StaticCx, id: ObjId) -> Option<Vec<String>> {
    let mut out: Vec<String> = game
        .obj(id)
        .def
        .subtypes
        .iter()
        .filter(|s| !LAND_TYPES.contains(&s.as_str()))
        .cloned()
        .collect();
    out.push("Plains".into());
    Some(out)
}

/// Grants "{T}: Add {W}." at the same timestamp as `Layer::LoseAllAbilities` so it is retained (Layer 6).
fn white_mana(_: &Game, _: &StaticCx, _: ObjId) -> Vec<AbilityDef> {
    vec![AbilityDef::WhiteManaAbility { effects: Vec::new(), cost: Vec::new() }]
}
