//! Convalescence: "At the beginning of your upkeep, if you have 10 or less life, you gain 1 life."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("Convalescence.ConvalescenceEffect", apply)];

/// Grants 1 life to the controller if their life total is 10 or less.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let controller = cx.controller();
    if game.player(controller).life <= 10 {
        gain_life(game, controller, 1);
    }
    Some(())
}
