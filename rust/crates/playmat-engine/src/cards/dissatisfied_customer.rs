//! Dissatisfied Customer: "When Dissatisfied Customer enters the battlefield, roll a six-sided die. If the result is
//! 3 or less, you lose that much life."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("DissatisfiedCustomer.DissatisfiedCustomerEffect", apply)];

/// Rolls a d6; if the result is 3 or less, the controller loses that much life.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let result = roll_die(game, you, 6, cx.source_id());
    if result <= 3 {
        lose_life(game, you, result);
    }
    Some(())
}
