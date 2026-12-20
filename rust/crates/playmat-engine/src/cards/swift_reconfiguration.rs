//! Swift Reconfiguration: "Flash. Enchant creature or Vehicle. Enchanted permanent is a Vehicle artifact with crew 5
//! and it loses all other card types."

use super::*;

/// Artifact subtypes (`SubTypeSet.ArtifactType` in `SubType.java`).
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
    "SwiftReconfiguration.SwiftReconfigurationEffect",
    is_attached,
    Layer::SetCardTypes(artifact_only),
)
.abilities(&["new CrewAbility(5)"])
.and_layers(&[
    Layer::SetSubTypes(artifact_and_vehicle),
    Layer::Ability(crew_ability),
])];

/// Matches the permanent this Aura is currently attached to while both remain on the battlefield.
fn is_attached(game: &Game, cx: &StaticCx, id: ObjId) -> bool {
    game.obj(cx.source).zone == Zone::Battlefield
        && game.attached(cx.source) == Some(id)
        && game.obj(id).zone == Zone::Battlefield
}

/// Replaces all card types with Artifact only (layer 4).
fn artifact_only(_game: &Game, _cx: &StaticCx, _id: ObjId) -> Option<Vec<CardType>> {
    Some(vec![CardType::Artifact])
}

/// Retains artifact subtypes (`retainAllArtifactSubTypes`) and adds Vehicle (layer 4).
fn artifact_and_vehicle(game: &Game, _cx: &StaticCx, id: ObjId) -> Option<Vec<String>> {
    let mut out: Vec<String> = game
        .obj(id)
        .def
        .subtypes
        .iter()
        .filter(|s| ARTIFACT_TYPES.contains(&s.as_str()))
        .cloned()
        .collect();
    if !out.iter().any(|s| s == "Vehicle") {
        out.push("Vehicle".into());
    }
    Some(out)
}

/// Grants crew 5 (layer 6).
fn crew_ability(_game: &Game, cx: &StaticCx, _id: ObjId) -> Vec<AbilityDef> {
    cx.abilities
        .iter()
        .cloned()
        .map(|mut a| {
            if let AbilityDef::SimpleActivatedAbility { ref mut rule, .. } = a {
                if rule.is_empty() {
                    *rule = "Crew 5 <i>(Tap any number of creatures you control with total power 5 or more: This Vehicle becomes an artifact creature until end of turn.)</i>".into();
                }
            }
            a
        })
        .collect()
}
