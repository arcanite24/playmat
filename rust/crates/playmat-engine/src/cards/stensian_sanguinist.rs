//! Stensian Sanguinist: "Whenever you attack, target creature gains deathtouch until end of turn. Whenever that
//! creature deals combat damage to a player this combat, this creature becomes prepared."

use super::*;
use crate::state::DelayedTrigger;

const DELAYED: &str = "StensianSanguinist.StensianSanguinistDelayedTriggeredAbility";
const BECOME_PREPARED: &str = "StensianSanguinist.BecomePreparedSource";

pub const HANDLERS: &[Handler] = &[
    Handler::effect("StensianSanguinist.StensianSanguinistEffect", apply),
    Handler::trigger(
        DELAYED,
        "new DealsDamageToAPlayerAllTriggeredAbility(new BecomePreparedSourceEffect(), StaticFilters.FILTER_PERMANENT_CREATURE, false, SetTargetPointer.PERMANENT, true, false)",
        delayed_check,
    ),
    Handler::effect(BECOME_PREPARED, become_prepared_source),
];

/// Registers a delayed trigger watching the targeted creature for combat damage to a player this combat.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(target) = cx.obj(0) else { return Some(()) };
    if game.obj(target).zone != Zone::Battlefield {
        return Some(());
    }
    let you = cx.controller();
    let check: TriggerHandler = serde_json::from_value(serde_json::json!(DELAYED)).ok()?;
    let effect: EffectDef = serde_json::from_value(serde_json::json!({
        "class": "CardEffect",
        "handler": BECOME_PREPARED,
    }))
    .ok()?;
    let ability = AbilityDef::TriggeredAbility {
        on: Trigger::CombatDamageToPlayerAll {
            filter: Filter(vec![Pred::Type { t: CardType::Creature }]),
            who: String::new(),
            damaged: false,
        },
        effects: vec![effect],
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
        check: Some(check),
        rule: "Whenever that creature deals combat damage to a player this combat, {this} becomes prepared.".into(),
    };
    let mut def = (*game.obj(cx.source.0).def).clone();
    def.abilities = vec![ability];
    let holder = game.create_obj(Arc::new(def), you, Zone::Command);
    game.obj_mut(holder).trigger_order = (1 << 32) + holder.0 as u64;
    let target_zcc = game.obj(target).zcc;
    game.obj_mut(holder).marks.push(format!("st:{}:{}", target.0, target_zcc));
    game.delayed_triggers.push(DelayedTrigger {
        holder,
        source: cx.source,
        targets: Vec::new(),
        target_zcc: Vec::new(),
        end_of_turn: true,
        until_end_of_next_turn: None,
        until_your_next_turn: None,
        once: false,
    });
    Some(())
}

/// Checks that the creature dealing combat damage is the targeted creature from when this ability resolved.
fn delayed_check(game: &Game, item: &StackItem) -> bool {
    if game
        .resolving_item
        .as_ref()
        .is_some_and(|r| r.from_delayed == item.from_delayed && r.card == item.card && r.ability == item.ability)
    {
        return true;
    }
    let Some(holder) = item.from_delayed else { return false };
    let Some((damager, damager_zcc)) = item.combat_damager else { return false };
    let key = format!("st:{}:{}", damager.0, damager_zcc);
    game.obj(holder).marks.iter().any(|m| m == &key)
}

/// Marks the source creature as prepared if it is still the same permanent on the battlefield.
fn become_prepared_source(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    if cx.source_on_battlefield(game) {
        become_prepared(game, cx.source.0);
    }
    Some(())
}
