//! Obsidian Fireheart: "{1}{R}{R}: Put a blaze counter on target land without a blaze counter on it. For as long as
//! that land has a blaze counter on it, it has 'At the beginning of your upkeep, this land deals 1 damage to you.'
//! (The land continues to burn after Obsidian Fireheart has left the battlefield.)"

use super::*;
use crate::state::ResolvedStatic;

const GAIN_HANDLER: &str = "ObsidianFireheart.ObsidianFireheartGainAbilityEffect";

pub const HANDLERS: &[Handler] = &[
    Handler::effect("ObsidianFireheart.ObsidianFireheartOneShotEffect", apply),
    Handler::continuous(GAIN_HANDLER, has_blaze_counter, Layer::Ability(burn_ability)).lasting(),
];

/// Registers an independent lasting continuous effect on the targeted land that grants the upkeep burn trigger for as
/// long as that land remains the same permanent with a blaze counter on it.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(land) = cx.obj(0) else { return Some(()) };
    if game.obj(land).zone != Zone::Battlefield {
        return Some(());
    }
    let handler: StaticHandler = serde_json::from_value(serde_json::json!(GAIN_HANDLER)).ok()?;
    let effect = EffectDef::CardStatic {
        handler,
        args: Vec::new(),
        effects: Vec::new(),
        filters: Vec::new(),
        abilities: Vec::new(),
    };
    let zcc = game.obj(land).zcc;
    let ts = game.timestamp();
    game.card_statics.push(ResolvedStatic {
        effect,
        source: land,
        controller: cx.controller(),
        timestamp: ts,
        targets: vec![(Target::Obj(land), zcc)],
        until_turn_of: None,
        lasting: true,
    });
    Some(())
}

/// Applies to the targeted land while it stays the same battlefield permanent and has at least one blaze counter.
fn has_blaze_counter(game: &Game, cx: &StaticCx, id: ObjId) -> bool {
    cx.target_obj(game, 0) == Some(id)
        && game.obj(id).zone == Zone::Battlefield
        && game.obj(id).counter("blaze") > 0
}

/// Grants "At the beginning of your upkeep, this land deals 1 damage to you."
fn burn_ability(_game: &Game, _cx: &StaticCx, _id: ObjId) -> Vec<AbilityDef> {
    vec![AbilityDef::TriggeredAbility {
        on: Trigger::StepBegins {
            step: "upkeep".into(),
            who: "you".into(),
            graveyard: false,
            suspended: false,
            command: false,
        },
        effects: vec![EffectDef::DamageControllerEffect { amount: crate::card::Amount::Fixed(1) }],
        targets: Vec::new(),
        optional: false,
        condition: None,
        trigger_condition: None,
        set_target_pointer: false,
        set_target_pointer_player: false,
        limit_per_turn: None,
        once_each_turn: false,
        modes: Vec::new(),
        mode_count: None,
        that_player_controls: false,
        that_player_name: None,
        that_player_owned: false,
        check: None,
        rule: "At the beginning of your upkeep, {this} deals 1 damage to you.".into(),
    }]
}
