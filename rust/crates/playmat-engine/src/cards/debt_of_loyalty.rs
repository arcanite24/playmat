//! Debt of Loyalty: "Regenerate target creature. You gain control of that creature if it regenerates this way."

use super::*;
use crate::state::{ControlChange, ControlUntil, ResolvedStatic};

const GAIN_CONTROL_ON_REGEN: &str = "DebtOfLoyalty.DebtOfLoyaltyRegenControlEffect";

pub const HANDLERS: &[Handler] = &[
    Handler::effect("DebtOfLoyalty.DebtOfLoyaltyEffect", apply),
    Handler::replacement(
        GAIN_CONTROL_ON_REGEN,
        &[EventType::Regenerate],
        regen_applies,
        regen_replace,
    ),
];

fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(target) = cx.obj(0) else { return Some(()) };
    if game.obj(target).zone != Zone::Battlefield {
        return Some(());
    }
    let zcc = game.obj(target).zcc;
    game.obj_mut(target).regen_shields += 1;
    let effect: EffectDef =
        serde_json::from_value(serde_json::json!({"class": "CardStatic", "handler": GAIN_CONTROL_ON_REGEN})).ok()?;
    let timestamp = game.timestamp();
    game.card_statics.push(ResolvedStatic {
        effect,
        source: cx.source_id(),
        controller: cx.controller(),
        timestamp,
        targets: vec![(Target::Obj(target), zcc)],
        until_turn_of: None,
        lasting: false,
    });
    Some(())
}

fn regen_applies(game: &Game, cx: &StaticCx, ev: &Event) -> bool {
    cx.left(game, 1) > 0
        && ev.target.is_some()
        && cx.target_obj(game, 0) == ev.target
}

fn regen_replace(game: &mut Game, cx: &StaticCx, ev: &mut Event) -> bool {
    let Some(target) = ev.target else { return false };
    cx.set_left(game, 0);
    if game.obj(target).zone == Zone::Battlefield && game.obj(target).controller != cx.controller {
        let zcc = game.obj(target).zcc;
        let before = game.obj(target).controller;
        game.control_changes.push(ControlChange {
            target,
            zcc,
            to: cx.controller,
            before,
            until: ControlUntil::Forever,
        });
        set_controller(game, target, cx.controller);
    }
    // Let the regeneration itself proceed.
    false
}
