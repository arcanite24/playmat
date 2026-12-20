//! Brine Elemental: "When this creature is turned face up, each opponent skips their next untap step."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("BrineElemental.BrineElementalEffect", apply)];

/// Adds one skipped untap step for each living opponent.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    for opp in game.opponents_of(cx.controller()) {
        game.skip_untap_steps.push(opp);
    }
    Some(())
}
