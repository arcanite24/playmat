//! Thran Foundry: "{1}, {T}, Exile Thran Foundry: Target player shuffles their graveyard into their library."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("ThranFoundry.ThranFoundryEffect", apply)];

/// Moves all cards from the targeted player's graveyard to their library, then shuffles that library.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(player) = cx.player(0) else {
        return Some(());
    };
    let gy = game.player(player).graveyard.clone();
    for c in gy {
        to_library(game, c, true);
    }
    let mut library = std::mem::take(&mut game.player_mut(player).library);
    game.rng.shuffle(&mut library);
    game.player_mut(player).library = library;
    Some(())
}
