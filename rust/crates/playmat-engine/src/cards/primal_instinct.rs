//! Primal Instinct: "Put a +1/+1 counter on target creature, then double the number of +1/+1 counters on that
//! creature." (Java class name is spelled `PrimalInstictEffect`.)

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("PrimalInstinct.PrimalInstictEffect", apply)];

/// Adds one +1/+1 counter to the targeted creature, then adds as many +1/+1 counters as it currently has.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let target = cx.obj(0)?;
    if game.obj(target).zone != Zone::Battlefield {
        return Some(());
    }
    let you = cx.controller();
    add_counters_by(game, target, "+1/+1", 1, Some(you));
    let count = game.obj(target).counter("+1/+1");
    if count > 0 {
        add_counters_by(game, target, "+1/+1", count, Some(you));
    }
    Some(())
}
