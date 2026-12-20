//! Endurance: "When this creature enters, up to one target player puts all the cards from their graveyard on the
//! bottom of their library in a random order."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("Endurance.EnduranceEffect", apply)];

/// Moves all cards from target player's graveyard to the bottom of their library in a random order.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(target) = cx.player(0) else { return Some(()) };
    let yard = game.player(target).graveyard.clone();
    if yard.is_empty() {
        return Some(());
    }
    if !put_on_library(game, d, target, &yard, false, false) {
        return None;
    }
    Some(())
}
