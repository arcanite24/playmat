//! Reminisce: "Target player shuffles their graveyard into their library."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("Reminisce.ReminisceEffect", apply)];

/// Moves all cards from target player's graveyard to the top of their library and shuffles if any were moved.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(player) = cx.player(0) else { return Some(()) };
    let gy = game.player(player).graveyard.clone();
    if gy.is_empty() {
        return Some(());
    }
    for c in gy {
        to_library(game, c, true);
    }
    let mut library = std::mem::take(&mut game.player_mut(player).library);
    game.rng.shuffle(&mut library);
    game.player_mut(player).library = library;
    Some(())
}
