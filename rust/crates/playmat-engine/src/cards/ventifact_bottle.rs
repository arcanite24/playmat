//! Ventifact Bottle: "At the beginning of your precombat main phase, if Ventifact Bottle has a charge counter on it,
//! tap it and remove all charge counters from it. Add {C} for each charge counter removed this way."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("VentifactBottle.VentifactBottleEffect", apply)];

/// Taps Ventifact Bottle, removes all charge counters from it, and adds {C} for each counter removed.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let src = cx.source_id();
    if !cx.source_on_battlefield(game) {
        return Some(());
    }
    tap(game, src);
    let amount = game.obj(src).counter("charge");
    game.obj_mut(src).counters.retain(|(n, _)| n != "charge");
    if amount > 0 {
        game.player_mut(you).mana_pool.colorless += amount as u32;
    }
    Some(())
}
