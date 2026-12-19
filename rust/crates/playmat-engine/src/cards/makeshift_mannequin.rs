//! Makeshift Mannequin: "Return target creature card from your graveyard to the battlefield with a mannequin counter
//! on it. For as long as that creature has a mannequin counter on it, it has \"When this creature becomes the target
//! of a spell or ability, sacrifice it.\""

use super::*;
use crate::card::PutCards;
use crate::state::ResolvedStatic;
use std::sync::OnceLock;

const GAIN_ABILITY: &str = "MakeshiftMannequin.MakeshiftMannequinGainAbilityEffect";

pub const HANDLERS: &[Handler] = &[
    Handler::effect("MakeshiftMannequin.MakeshiftMannequinEffect", apply),
    Handler::continuous(
        "MakeshiftMannequin.MakeshiftMannequinGainAbilityEffect",
        has_mannequin_counter,
        Layer::Ability(sacrifice_when_targeted),
    )
    .lasting(),
];

/// Returns the targeted creature card from your graveyard to the battlefield with a mannequin counter and registers
/// the lasting ability-granting effect while it keeps a mannequin counter.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let Some(card) = cx.obj(0) else { return Some(()) };
    if game.obj(card).zone != Zone::Graveyard {
        return Some(());
    }
    let handler: StaticHandler = serde_json::from_value(serde_json::json!(GAIN_ABILITY)).ok()?;
    let effect = EffectDef::CardStatic {
        handler,
        args: Vec::new(),
        effects: Vec::new(),
        filters: Vec::new(),
        abilities: Vec::new(),
    };
    let next_zcc = game.obj(card).zcc + 1;
    let timestamp = game.timestamp();
    game.card_statics.push(ResolvedStatic {
        effect,
        source: cx.source_id(),
        controller: you,
        timestamp,
        targets: vec![(Target::Obj(card), next_zcc)],
        until_turn_of: None,
        lasting: true,
    });
    if !put_cards(game, d, you, &[card], PutCards::Battlefield) {
        return None;
    }
    if game.obj(card).zone == Zone::Battlefield {
        add_entering_counters_by(game, card, "mannequin", 1, Some(you));
    }
    Some(())
}

/// Applies only to the returned permanent while it stays on the battlefield with at least one mannequin counter.
fn has_mannequin_counter(game: &Game, cx: &StaticCx, id: ObjId) -> bool {
    game.obj(id).zone == Zone::Battlefield && cx.target_obj(game, 0) == Some(id) && game.obj(id).counter("mannequin") > 0
}

fn sacrifice_when_targeted(_: &Game, _: &StaticCx, _: ObjId) -> Vec<AbilityDef> {
    sacrifice_when_targeted_def().into_iter().collect()
}

/// `new BecomesTargetSourceTriggeredAbility(new SacrificeSourceEffect())`, with its rule text.
fn sacrifice_when_targeted_def() -> Option<AbilityDef> {
    static ABILITY: OnceLock<Option<AbilityDef>> = OnceLock::new();
    ABILITY
        .get_or_init(|| {
            serde_json::from_value(serde_json::json!({
                "class": "TriggeredAbility",
                "effects": [{"class": "SacrificeSourceEffect"}],
                "on": {"abilities": true, "e": "becomes_target_of_spell", "filter": []},
                "optional": false,
                "set_target_pointer": false,
                "rule": "When {this} becomes the target of a spell or ability, sacrifice it."
            }))
            .ok()
        })
        .clone()
}
