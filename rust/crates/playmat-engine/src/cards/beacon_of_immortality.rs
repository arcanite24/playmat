//! Beacon of Immortality: "Double target player's life total. Shuffle Beacon of Immortality into its owner's library."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("BeaconOfImmortality.BeaconOfImmortalityEffect", apply)];

/// Doubles target player's life total: positive life gains that much, negative life loses the absolute value
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(p) = cx.player(0) else { return Some(()) };
    let amount = game.player(p).life;
    if amount < 0 {
        lose_life_by(game, p, -amount, Some(cx.source_id()), false);
    } else if amount > 0 {
        gain_life(game, p, amount);
    }
    Some(())
}
