//! Shyft: "At the beginning of your upkeep, you may have Shyft become the color or colors of your choice."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("Shyft.ShyftEffect", apply)];

/// Matches XMage's `BecomesColorOrColorsTargetEffect.apply`, which looks up `source.getFirstTarget()` (always null
/// on Shyft's untargeted upkeep trigger) and returns false without prompting for a color.
fn apply(_game: &mut Game, _d: &mut dyn Decider, _cx: &EffectCx) -> Option<()> {
    Some(())
}
