//! Harbinger of the Seas: "Nonbasic lands are Islands."

use super::*;

const LAND_SUBTYPES: &[&str] = &[
    "Forest",
    "Island",
    "Mountain",
    "Plains",
    "Swamp",
    "Cave",
    "Desert",
    "Dimension",
    "Gate",
    "Lair",
    "Locus",
    "Mine",
    "Planet",
    "Power-Plant",
    "Reef",
    "Sphere",
    "Tower",
    "Town",
    "Urza's",
];

pub const HANDLERS: &[Handler] = &[Handler::continuous(
    "HarbingerOfTheSeas.HarbingerOfTheSeasEffect",
    is_nonbasic_land,
    Layer::SetSubTypes(make_island),
)
.and_layers(&[Layer::LoseAllAbilities, Layer::Ability(blue_mana)])];

/// Matches nonbasic lands on the battlefield while Harbinger of the Seas remains on the battlefield.
fn is_nonbasic_land(game: &Game, cx: &StaticCx, id: ObjId) -> bool {
    if game.obj(cx.source).zone != Zone::Battlefield {
        return false;
    }
    let o = game.obj(id);
    o.zone == Zone::Battlefield
        && !o.phased_out
        && game.has_type(id, CardType::Land)
        && !game.has_supertype(id, "BASIC")
}

/// Replaces all land subtypes with Island while preserving any non-land subtypes (Layer 4).
fn make_island(game: &Game, _cx: &StaticCx, id: ObjId) -> Option<Vec<String>> {
    let mut out: Vec<String> = game
        .obj(id)
        .def
        .subtypes
        .iter()
        .filter(|s| !LAND_SUBTYPES.contains(&s.as_str()))
        .cloned()
        .collect();
    if !out.iter().any(|s| s == "Island") {
        out.push("Island".into());
    }
    Some(out)
}

/// Grants "{T}: Add {U}." intrinsically to Islands.
fn blue_mana(_: &Game, _: &StaticCx, _: ObjId) -> Vec<AbilityDef> {
    vec![AbilityDef::BlueManaAbility { effects: Vec::new(), cost: Vec::new() }]
}
