//! Minimus Containment: "Enchant nonland permanent. Enchanted permanent is a Treasure artifact with
//! '{T}, Sacrifice this artifact: Add one mana of any color,' and it loses all other abilities."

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

const TREASURE_RULE: &str = "{T}, Sacrifice this artifact: Add one mana of any color.";

pub const HANDLERS: &[Handler] = &[Handler::continuous(
    "MinimusContainment.MinimusContainmentEffect",
    is_attached,
    Layer::SetCardTypes(set_types),
)
.and_layers(&[
    Layer::SetSubTypes(set_subtypes),
    Layer::LoseAllAbilities,
    Layer::Ability(treasure_ability),
])];

/// Matches the permanent this Aura is currently attached to.
fn is_attached(game: &Game, cx: &StaticCx, id: ObjId) -> bool {
    game.attached(cx.source) == Some(id)
}

/// Replaces all card types with Artifact only.
fn set_types(_game: &Game, _cx: &StaticCx, _id: ObjId) -> Option<Vec<CardType>> {
    Some(vec![CardType::Artifact])
}

/// Retains artifact subtypes (`retainAllArtifactSubTypes`) and adds Treasure.
fn set_subtypes(game: &Game, _cx: &StaticCx, id: ObjId) -> Option<Vec<String>> {
    let mut out: Vec<String> = game
        .obj(id)
        .def
        .subtypes
        .iter()
        .filter(|s| ARTIFACT_TYPES.contains(&s.as_str()))
        .cloned()
        .collect();
    if !out.iter().any(|s| s == "Treasure") {
        out.push("Treasure".into());
    }
    Some(out)
}

/// Grants the Treasure mana ability at the same timestamp as `Layer::LoseAllAbilities` so it is not removed.
fn treasure_ability(_game: &Game, _cx: &StaticCx, _id: ObjId) -> Vec<AbilityDef> {
    vec![AbilityDef::AnyColorManaAbility {
        amount: 1,
        effects: Vec::new(),
        cost: vec![CostDef::SacrificeSourceCost],
        no_tap: false,
        rule: TREASURE_RULE.into(),
    }]
}
