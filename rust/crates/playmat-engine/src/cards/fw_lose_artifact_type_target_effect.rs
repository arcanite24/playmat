//! `LoseArtifactTypeTargetEffect(Duration.EndOfTurn)`: removes the Artifact card type and all
//! artifact subtypes from the targeted permanent until end of turn (Neurok Transmuter).

use super::*;

/// Artifact subtypes (`SubTypeSet.ArtifactType` in `SubType.java`, TitleCase matching `card.rs`).
const ARTIFACT_TYPES: &[&str] = &[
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
    "LoseArtifactTypeTargetEffect",
    affects,
    Layer::SetCardTypes(remove_artifact_type),
)
.args(&["one_of:Duration.EndOfTurn"])
.and_layers(&[Layer::SetSubTypes(remove_artifact_subtypes)])];

/// Matches the resolved target permanent while it remains the same object on the battlefield.
fn affects(game: &Game, cx: &StaticCx, id: ObjId) -> bool {
    cx.target_obj(game, 0) == Some(id) && game.obj(id).zone == Zone::Battlefield
}

/// Removes `CardType::Artifact` from the object's base/current card types (layer 4).
fn remove_artifact_type(game: &Game, _cx: &StaticCx, id: ObjId) -> Option<Vec<CardType>> {
    let kept = game
        .obj(id)
        .def
        .types
        .iter()
        .copied()
        .filter(|t| *t != CardType::Artifact)
        .collect();
    Some(kept)
}

/// Removes all artifact subtypes (`SubTypeSet.ArtifactType`) while preserving other subtypes (layer 4).
fn remove_artifact_subtypes(game: &Game, _cx: &StaticCx, id: ObjId) -> Option<Vec<String>> {
    let kept = game
        .obj(id)
        .def
        .subtypes
        .iter()
        .filter(|s| !ARTIFACT_TYPES.contains(&s.as_str()))
        .cloned()
        .collect();
    Some(kept)
}
