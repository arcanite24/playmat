//! Vraska, the Silencer: "Whenever a nontoken creature an opponent controls dies, you may pay {1}. If you do, return
//! that card to the battlefield tapped under your control. It's a Treasure artifact with '{T}, Sacrifice this artifact:
//! Add one mana of any color,' and it loses all other card types."

use super::*;
use crate::card::{AbilityDef, CardType, CostDef, PutCards};
use crate::state::ResolvedStatic;

const CONTINUOUS: &str = "VraskaTheSilencer.VraskaTheSilencerContinuousEffect";

/// Artifact subtypes (`SubTypeSet.ArtifactType`, TitleCase matching `card.rs`'s `NON_CREATURE_TYPES`).
const ARTIFACT_TYPES: [&str; 24] = [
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

pub const HANDLERS: &[Handler] = &[
    Handler::effect("VraskaTheSilencer.VraskaTheSilencerEffect", apply),
    Handler::continuous(
        "VraskaTheSilencer.VraskaTheSilencerContinuousEffect",
        is_returned_card,
        Layer::SetCardTypes(set_card_types),
    )
    .and_layers(&[
        Layer::SetSubTypes(set_subtypes),
        Layer::Ability(treasure_ability),
    ]),
];

/// Registers the Treasure-artifact continuous effect for `zcc + 1` before moving each dying card from the graveyard
/// to the battlefield tapped under your control, so it enters with the modified types.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let cards: Vec<ObjId> = cx.objs(0).into_iter().filter(|c| game.obj(*c).zone == Zone::Graveyard).collect();
    if cards.is_empty() {
        return Some(());
    }
    let handler: StaticHandler = serde_json::from_value(serde_json::json!(CONTINUOUS)).ok()?;
    let effect = EffectDef::CardStatic {
        handler,
        args: Vec::new(),
        effects: Vec::new(),
        filters: Vec::new(),
        abilities: Vec::new(),
    };
    for &c in &cards {
        let next_zcc = game.obj(c).zcc + 1;
        let r = ResolvedStatic {
            effect: effect.clone(),
            source: cx.source_id(),
            controller: you,
            timestamp: game.timestamp(),
            targets: vec![(Target::Obj(c), next_zcc)],
            until_turn_of: None,
            lasting: true,
        };
        game.card_statics.push(r);
    }
    if !put_cards(game, d, you, &cards, PutCards::BattlefieldTapped) {
        return None;
    }
    Some(())
}

/// Applies to the returned permanent while it stays on the battlefield with the matching zone-change count.
fn is_returned_card(game: &Game, cx: &StaticCx, id: ObjId) -> bool {
    game.obj(id).zone == Zone::Battlefield && cx.target_obj(game, 0) == Some(id)
}

/// Replaces all card types with Artifact (layer 4).
fn set_card_types(_game: &Game, _cx: &StaticCx, _id: ObjId) -> Option<Vec<CardType>> {
    Some(vec![CardType::Artifact])
}

/// Retains artifact subtypes only and adds Treasure (layer 4).
fn set_subtypes(game: &Game, _cx: &StaticCx, id: ObjId) -> Option<Vec<String>> {
    let mut kept: Vec<String> = game
        .obj(id)
        .def
        .subtypes
        .iter()
        .filter(|s| ARTIFACT_TYPES.contains(&s.as_str()))
        .cloned()
        .collect();
    if !kept.iter().any(|s| s == "Treasure") {
        kept.push("Treasure".into());
    }
    Some(kept)
}

/// Grants the Treasure mana ability (layer 6).
fn treasure_ability(_game: &Game, _cx: &StaticCx, _id: ObjId) -> Vec<AbilityDef> {
    vec![AbilityDef::AnyColorManaAbility {
        amount: 1,
        effects: Vec::new(),
        cost: vec![CostDef::SacrificeSourceCost],
        no_tap: false,
        rule: "{T}, Sacrifice this artifact: Add one mana of any color.".into(),
    }]
}
