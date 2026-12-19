//! Soldevi Digger: "{2}: Put the top card of your graveyard on the bottom of your library."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("SoldeviDigger.SoldeviDiggerEffect", apply)];

/// Moves the top (most recently added) card of the controller's graveyard to the bottom of their library.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    if let Some(top_card) = game.player(you).graveyard.last().copied() {
        to_library(game, top_card, false);
    }
    Some(())
}
