//! Phantasmal Terrain: "Enchant land. As Phantasmal Terrain enters, choose a basic land type.
//! Enchanted land is the chosen type."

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
    "PhantasmalTerrain.PhantasmalTerrainContinuousEffect",
    is_enchanted_with_choice,
    Layer::SetSubTypes(set_chosen_land_type),
)
.and_layers(&[Layer::LoseAllAbilities, Layer::Ability(chosen_land_mana)])];

/// Reads the basic land type chosen by `ChooseBasicLandTypeEffect` from `obj.info`.
fn chosen_land_type(game: &Game, source: ObjId) -> Option<&'static str> {
    let (_, val) = game.obj(source).info.iter().find(|(k, _)| k == "chosen color")?;
    let text = val.strip_prefix("<font color = 'blue'>").unwrap_or(val);
    let text = text.strip_suffix("</font>").unwrap_or(text);
    let land = text.strip_prefix("Chosen basic land type: ")?;
    ["Plains", "Island", "Swamp", "Mountain", "Forest"].into_iter().find(|t| *t == land)
}

fn is_enchanted_with_choice(game: &Game, cx: &StaticCx, id: ObjId) -> bool {
    game.obj(cx.source).zone == Zone::Battlefield
        && game.obj(id).zone == Zone::Battlefield
        && game.attached(cx.source) == Some(id)
        && chosen_land_type(game, cx.source).is_some()
}

/// Replaces all land subtypes with the chosen basic land type while preserving any non-land subtypes (layer 4).
fn set_chosen_land_type(game: &Game, cx: &StaticCx, id: ObjId) -> Option<Vec<String>> {
    let chosen = chosen_land_type(game, cx.source)?;
    let mut out: Vec<String> = game
        .obj(id)
        .def
        .subtypes
        .iter()
        .filter(|s| !LAND_TYPES.contains(&s.as_str()))
        .cloned()
        .collect();
    out.push(chosen.to_string());
    Some(out)
}

/// Grants the basic land mana ability matching the chosen land type (layer 6).
fn chosen_land_mana(game: &Game, cx: &StaticCx, _id: ObjId) -> Vec<AbilityDef> {
    let Some(chosen) = chosen_land_type(game, cx.source) else {
        return Vec::new();
    };
    let (effects, cost) = (Vec::new(), Vec::new());
    vec![match chosen {
        "Plains" => AbilityDef::WhiteManaAbility { effects, cost },
        "Island" => AbilityDef::BlueManaAbility { effects, cost },
        "Swamp" => AbilityDef::BlackManaAbility { effects, cost },
        "Mountain" => AbilityDef::RedManaAbility { effects, cost },
        _ => AbilityDef::GreenManaAbility { effects, cost },
    }]
}
