//! Boing!: "Return target creature to its owner's hand, then roll a six-sided die. If the result is 3 or less,
//! scry a number of cards equal to the result."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("Boing.BoingEffect", apply)];

/// Rolls a d6; on 3 or less, the controller scries that many cards.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let result = roll_die(game, you, 6, cx.source_id());
    if result <= 3 && !scry(game, d, you, result, "Scry") {
        return None;
    }
    Some(())
}
