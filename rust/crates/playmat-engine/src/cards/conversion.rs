//! Conversion: "At the beginning of your upkeep, sacrifice Conversion unless you pay {W}{W}. All Mountains are
//! Plains."

use super::*;

/// Land subtypes (`SubTypeSet.BasicLandType` and `SubTypeSet.NonBasicLandType`).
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
    "Conversion.ConversionEffect",
    is_mountain,
    Layer::SetSubTypes(set_plains),
)
.and_layers(&[Layer::LoseAllAbilities, Layer::Ability(white_mana)])];

/// Matches land permanents with the Mountain subtype without recursing into `Layer::SetSubTypes`.
fn is_mountain(game: &Game, cx: &StaticCx, id: ObjId) -> bool {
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

/// Replaces all land subtypes with Plains while preserving non-land subtypes (layer 4).
fn set_plains(game: &Game, _cx: &StaticCx, id: ObjId) -> Option<Vec<String>> {
    let mut out: Vec<String> = game
        .obj(id)
        .def
        .subtypes
        .iter()
        .filter(|s| !LAND_SUBTYPES.contains(&s.as_str()))
        .cloned()
        .collect();
    if !out.iter().any(|s| s == "Plains") {
        out.push("Plains".into());
    }
    Some(out)
}

/// Grants "{T}: Add {W}." at the same timestamp as `Layer::LoseAllAbilities` so it is not removed (layer 6).
fn white_mana(_game: &Game, _cx: &StaticCx, _id: ObjId) -> Vec<AbilityDef> {
    vec![AbilityDef::WhiteManaAbility { effects: Vec::new(), cost: Vec::new() }]
}
