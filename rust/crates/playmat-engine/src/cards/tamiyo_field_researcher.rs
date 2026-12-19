//! Tamiyo, Field Researcher: "+1: Choose up to two target creatures. Until your next turn, whenever either of those
//! creatures deals combat damage, you draw a card."

use super::*;
use crate::card::{AbilityDef, Amount, Filter};
use crate::state::DelayedTrigger;

const DELAYED: &str = "TamiyoFieldResearcher.TamiyoFieldResearcherDelayedTriggeredAbility";

pub const HANDLERS: &[Handler] = &[
    Handler::effect("TamiyoFieldResearcher.TamiyoFieldResearcherEffect1", apply),
    Handler::trigger(
        "TamiyoFieldResearcher.TamiyoFieldResearcherDelayedTriggeredAbility",
        "new DealsDamageToAnyTriggeredAbility(Zone.BATTLEFIELD, new DrawCardSourceControllerEffect(1, true), StaticFilters.FILTER_PERMANENT_CREATURE, SetTargetPointer.PERMANENT, true, false)",
        delayed_check,
    ),
];

/// Creates a delayed triggered ability watching the chosen target creatures until your next turn.
/// `Trigger::DealsDamage` fires once per source per combat damage batch, so two targeted creatures dealing
/// combat damage at the same time trigger this twice, matching Java.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let targets: Vec<ObjId> = cx.objs(0);
    if targets.is_empty() {
        return Some(());
    }
    let check: TriggerHandler = serde_json::from_value(serde_json::json!(DELAYED)).ok()?;
    let ability = AbilityDef::TriggeredAbility {
        on: Trigger::DealsDamage { filter: Some(Filter(Vec::new())), only_combat: true },
        effects: vec![EffectDef::DrawCardSourceControllerEffect { amount: Amount::Fixed(1) }],
        targets: Vec::new(),
        optional: false,
        condition: None,
        trigger_condition: None,
        set_target_pointer: true,
        set_target_pointer_player: false,
        limit_per_turn: None,
        once_each_turn: false,
        modes: Vec::new(),
        mode_count: None,
        that_player_controls: false,
        that_player_name: None,
        that_player_owned: false,
        check: Some(check),
        rule: "Until your next turn, whenever either of those creatures deals combat damage, you draw a card.".into(),
    };
    let mut def = (*game.obj(cx.source.0).def).clone();
    def.abilities = vec![ability];
    let holder = game.create_obj(Arc::new(def), cx.controller(), Zone::Command);
    game.obj_mut(holder).trigger_order = (1 << 32) + holder.0 as u64;
    let target_objs: Vec<Target> = targets.iter().copied().map(Target::Obj).collect();
    let target_zccs: Vec<u32> = targets.iter().map(|&o| game.obj(o).zcc).collect();
    game.delayed_triggers.push(DelayedTrigger {
        holder,
        source: cx.source,
        targets: vec![target_objs],
        target_zcc: vec![target_zccs],
        end_of_turn: false,
        // Cleaned up at the end of your next turn; `delayed_check` stops firing once your next turn begins.
        until_end_of_next_turn: Some((cx.controller(), game.turn)),
        until_your_next_turn: None,
        once: false,
    });
    Some(())
}

/// Checks that the delayed trigger has not expired (`Duration.UntilYourNextTurn`) and that the creature dealing
/// combat damage is one of the creatures chosen when Tamiyo's ability resolved.
fn delayed_check(game: &Game, item: &StackItem) -> bool {
    if game
        .resolving_item
        .as_ref()
        .is_some_and(|r| r.from_delayed == item.from_delayed && r.card == item.card && r.ability == item.ability)
    {
        return true;
    }
    if item.x <= 0 {
        return false;
    }
    let Some(holder) = item.from_delayed else { return false };
    let Some(dt) = game.delayed_triggers.iter().find(|d| d.holder == holder) else { return false };
    if let Some((you, created_turn)) = dt.until_end_of_next_turn {
        if game.active == Some(you) && game.turn > created_turn {
            return false;
        }
    }
    let Some(Target::Obj(damager)) = item.targets.first().and_then(|ts| ts.first()).copied() else {
        return false;
    };
    let Some(&damager_zcc) = item.target_zcc.first().and_then(|zs| zs.first()) else {
        return false;
    };
    let (Some(ts), Some(zs)) = (dt.targets.first(), dt.target_zcc.first()) else {
        return false;
    };
    ts.iter().zip(zs.iter()).any(|(t, z)| *t == Target::Obj(damager) && *z == damager_zcc)
}
