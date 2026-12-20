//! Swooping Pteranodon: "Flying, haste. Whenever Swooping Pteranodon or another Dinosaur with flying you control
//! enters, gain control of target creature an opponent controls until end of turn. Untap that creature. It gains
//! flying and haste until end of turn. At the beginning of the next end step, target land deals 3 damage to that
//! creature."

use super::*;
use crate::state::Delayed;

const DAMAGE_EFFECT: &str = "SwoopingPteranodon.SwoopingPteranodonDamageEffect";

pub const HANDLERS: &[Handler] = &[
    Handler::effect("SwoopingPteranodon.SwoopingPteranodonCreateDelayedTriggerEffect", apply),
    Handler::effect(DAMAGE_EFFECT, damage_effect),
];

/// Schedules a delayed trigger at the beginning of the next end step where a chosen target land deals 3 damage to
/// the targeted creature.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(target) = cx.obj(0) else { return Some(()) };
    if game.obj(target).zone != Zone::Battlefield {
        return Some(());
    }
    let effect: EffectDef = serde_json::from_value(serde_json::json!({
        "class": "CardEffect",
        "handler": DAMAGE_EFFECT,
    }))
    .ok()?;
    let land_target: TargetDef = serde_json::from_value(serde_json::json!({
        "class": "TargetPermanent",
        "filter": [{"p": "type", "t": "LAND"}],
        "min": 1,
        "max": 1,
    }))
    .ok()?;
    let delayed = Delayed {
        rule: "At the beginning of the next end step, target land deals 3 damage to that creature.".into(),
        sacrifice: Vec::new(),
        warp_exile: Vec::new(),
        effects: vec![effect],
        source_zcc: cx.source.1,
        fixed: vec![(target, game.obj(target).zcc)],
        return_tapped: Vec::new(),
        targets: vec![land_target],
        condition: None,
    };
    game.at_next_end_step
        .push(StackItem { delayed: Some(Arc::new(delayed)), ..StackItem::spell(cx.source.0, cx.controller()) });
    Some(())
}

/// Has the target land deal 3 damage to the saved creature if both are still valid permanents on the battlefield.
fn damage_effect(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(land) = cx.obj(0) else { return Some(()) };
    let Some(&(creature, creature_zcc)) = cx.item.delayed.as_ref().and_then(|dl| dl.fixed.first()) else {
        return Some(());
    };
    if game.obj(land).zone == Zone::Battlefield
        && game.obj(creature).zone == Zone::Battlefield
        && game.obj(creature).zcc == creature_zcc
    {
        deal_damage(game, land, Target::Obj(creature), 3, false);
    }
    Some(())
}
