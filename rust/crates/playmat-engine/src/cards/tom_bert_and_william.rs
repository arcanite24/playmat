//! Tom, Bert, and William: "When Tom, Bert, and William die, if they were a creature, return them to the battlefield.
//! They're an artifact. (They're no longer a creature.)"

use super::*;
use crate::state::ResolvedStatic;

const ARTIFACT_STATIC: &str = "TomBertAndWilliam.TomBertAndWilliamBecomeArtifactEffect";

pub const HANDLERS: &[Handler] = &[
    Handler::trigger(
        "TomBertAndWilliam.TomBertAndWilliamDiesAbility",
        "new DiesSourceTriggeredAbility(new TomBertAndWilliamReturnEffect(), false)",
        dies_if_creature,
    ),
    Handler::effect("TomBertAndWilliam.TomBertAndWilliamReturnEffect", apply_return),
    Handler::continuous(
        "TomBertAndWilliam.TomBertAndWilliamBecomeArtifactEffect",
        is_target_permanent,
        Layer::SetCardTypes(set_types),
    )
    .and_layers(&[Layer::SetSubTypes(set_subtypes)]),
];

/// Checks whether the dying permanent was a creature when it died.
/// If this permanent died while affected by its own `TomBertAndWilliamBecomeArtifactEffect` (matching the battlefield
/// zcc saved on `item.ability`), it was an artifact rather than a creature.
fn dies_if_creature(game: &Game, item: &StackItem) -> bool {
    let id = item.card;
    let o = game.obj(id);
    if o.zone == Zone::Battlefield {
        return game.has_type(id, CardType::Creature);
    }
    if let Some((_, src_zcc)) = item.ability {
        let was_artifact_only = game.card_statics.iter().any(|r| {
            matches!(&r.effect, EffectDef::CardStatic { handler, .. } if handler.java() == ARTIFACT_STATIC)
                && r.targets.iter().any(|(t, z)| *t == Target::Obj(id) && (*z == src_zcc || *z + 1 == src_zcc))
        });
        if was_artifact_only {
            return false;
        }
    }
    o.lki_def.as_ref().unwrap_or(&o.def).types.contains(&CardType::Creature)
}

/// Returns Tom, Bert, and William from the graveyard to the battlefield under its owner's control, then applies the
/// lasting artifact-only continuous effect to that new permanent.
fn apply_return(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let card = cx.source_id();
    if game.obj(card).zone != Zone::Graveyard {
        return Some(());
    }
    let owner = game.obj(card).owner;
    enter_battlefield(game, d, card, owner, false);
    if d.stopped() {
        return None;
    }
    if game.obj(card).zone == Zone::Battlefield {
        let zcc = game.obj(card).zcc;
        let effect: EffectDef =
            serde_json::from_value(serde_json::json!({"class": "CardStatic", "handler": ARTIFACT_STATIC})).ok()?;
        let timestamp = game.timestamp();
        game.card_statics.push(ResolvedStatic {
            effect,
            source: card,
            controller: cx.controller(),
            timestamp,
            targets: vec![(Target::Obj(card), zcc)],
            until_turn_of: None,
            lasting: true,
        });
    }
    Some(())
}

/// Applies only to the returned permanent while it keeps the zcc recorded when it returned.
fn is_target_permanent(game: &Game, cx: &StaticCx, id: ObjId) -> bool {
    cx.target_obj(game, 0) == Some(id) && game.obj(id).zone == Zone::Battlefield
}

/// Adds Artifact and removes Creature from the permanent's card types (Layer 4).
fn set_types(game: &Game, _cx: &StaticCx, id: ObjId) -> Option<Vec<CardType>> {
    let mut types: Vec<CardType> =
        game.obj(id).def.types.iter().copied().filter(|t| *t != CardType::Creature).collect();
    if !types.contains(&CardType::Artifact) {
        types.push(CardType::Artifact);
    }
    Some(types)
}

/// Removes all creature subtypes while preserving non-creature subtypes (Layer 4).
fn set_subtypes(game: &Game, _cx: &StaticCx, id: ObjId) -> Option<Vec<String>> {
    Some(
        game.obj(id)
            .def
            .subtypes
            .iter()
            .filter(|s| crate::card::NON_CREATURE_TYPES.contains(&s.as_str()))
            .cloned()
            .collect(),
    )
}
