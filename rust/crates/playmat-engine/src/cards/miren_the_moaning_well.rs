//! Miren, the Moaning Well: "{T}: Add {C}. {3}, {T}, Sacrifice a creature: You gain life equal to the sacrificed
//! creature's toughness."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("MirenTheMoaningWell.MirenTheMoaningWellEffect", apply)];

/// Gains life equal to the toughness of the creature sacrificed as part of the activation cost.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let amount = cx.item.sacrificed_toughness.unwrap_or(0);
    if amount > 0 {
        gain_life(game, cx.controller(), amount);
    }
    Some(())
}
