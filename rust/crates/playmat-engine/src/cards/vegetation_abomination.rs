//! Vegetation Abomination: "Deathtouch. {T}, Sacrifice Vegetation Abomination: Roll a six-sided die. You gain life
//! equal to the result."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("VegetationAbomination.VegetationAbominationEffect", apply)];

/// Rolls a six-sided die and gains life equal to the result.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let amount = roll_die(game, you, 6, cx.source_id());
    if amount > 0 {
        gain_life(game, you, amount);
    }
    Some(())
}
