//! Sugar Coat: "Flash. Enchant creature or Food. Enchanted permanent is a colorless Food artifact with
//! \"{2}, {T}, Sacrifice this artifact: You gain 3 life\" and loses all other card types and abilities."

use super::*;

/// Artifact subtypes from `SubType.getArtifactTypes()` (`SubTypeSet.ArtifactType`).
const ARTIFACT_SUBTYPES: &[&str] = &[
    "Attraction",
    "Blood",
    "Bobblehead",
    "Book",
    "Clue",
    "Communicator",
    "Contraption",
    "Equipment",
    "Food",
    "Fortification",
    "Gold",
    "Heartwood",
    "Incubator",
    "Infinity",
    "Junk",
    "Lander",
    "Map",
    "Mutagen",
    "Powerstone",
    "Spacecraft",
    "Stone",
    "Treasure",
    "Vehicle",
    "Vibranium",
];

pub const HANDLERS: &[Handler] = &[Handler::continuous(
    "SugarCoat.SugarCoatEffect",
    attached_permanent,
    Layer::SetCardTypes(set_types),
)
.abilities(&["new FoodAbility()"])
.and_layers(&[
    Layer::SetSubTypes(set_subtypes),
    Layer::Color(colorless),
    Layer::LoseAllAbilities,
    Layer::Ability(food_ability),
])];

/// Applies to the permanent this Aura is currently attached to while both remain on the battlefield.
fn attached_permanent(game: &Game, cx: &StaticCx, id: ObjId) -> bool {
    game.obj(cx.source).zone == Zone::Battlefield
        && game.attached(cx.source) == Some(id)
        && game.obj(id).zone == Zone::Battlefield
}

/// Replaces all card types with Artifact in Layer 4.
fn set_types(_: &Game, _: &StaticCx, _: ObjId) -> Option<Vec<CardType>> {
    Some(vec![CardType::Artifact])
}

/// Retains only artifact subtypes and adds Food in Layer 4 (`retainAllArtifactSubTypes` + `addSubType(FOOD)`).
fn set_subtypes(game: &Game, _: &StaticCx, id: ObjId) -> Option<Vec<String>> {
    let mut subtypes: Vec<String> =
        game.obj(id).def.subtypes.iter().filter(|s| ARTIFACT_SUBTYPES.contains(&s.as_str())).cloned().collect();
    if !subtypes.iter().any(|s| s == "Food") {
        subtypes.push("Food".into());
    }
    Some(subtypes)
}

/// Sets color to colorless in Layer 5.
fn colorless(_: &Game, _: &StaticCx, _: ObjId) -> Option<(Vec<crate::card::Color>, bool)> {
    Some((Vec::new(), true))
}

/// Grants `FoodAbility` in Layer 6 at the same timestamp as `LoseAllAbilities`, so it is kept.
fn food_ability(_: &Game, cx: &StaticCx, _: ObjId) -> Vec<crate::card::AbilityDef> {
    cx.abilities.to_vec()
}
