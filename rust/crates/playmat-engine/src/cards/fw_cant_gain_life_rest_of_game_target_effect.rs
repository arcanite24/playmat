//! `CantGainLifeRestOfGameTargetEffect()` (Stigma Lasher): target player can't gain life for the rest of the game.

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("CantGainLifeRestOfGameTargetEffect", apply)];

/// Marks the target player as unable to gain life for the remainder of the game.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    if let Some(p) = cx.player(0) {
        game.player_mut(p).cant_gain_life = true;
    }
    Some(())
}
