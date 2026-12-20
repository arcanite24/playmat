//! Nils, Discipline Enforcer: "At the beginning of your end step, for each player, put a +1/+1 counter on up to one
//! target creature that player controls."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("NilsDisciplineEnforcer.NilsDisciplineEnforcerCountersEffect", apply)];

/// Puts a +1/+1 counter on each targeted creature across all player target groups (`ForEachPlayerTargetsAdjuster`).
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    for i in 0..cx.legal.len() {
        if let Some(target) = cx.obj(i) {
            if game.obj(target).zone == Zone::Battlefield {
                put_counters(game, target, "+1/+1", 1, you);
            }
        }
    }
    Some(())
}
