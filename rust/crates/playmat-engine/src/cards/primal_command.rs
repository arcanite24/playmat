//! Primal Command: "target player shuffles their graveyard into their library"

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("PrimalCommand.PrimalCommandShuffleGraveyardEffect", apply)];

/// Moves all cards in the targeted player's graveyard to the top of their library and shuffles if any moved.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let player = cx.player(0)?;
    let gy = game.player(player).graveyard.clone();
    let mut moved = false;
    for c in gy {
        if game.obj(c).zone == Zone::Graveyard {
            to_library(game, c, true);
            moved = true;
        }
    }
    if moved {
        let mut library = std::mem::take(&mut game.player_mut(player).library);
        game.rng.shuffle(&mut library);
        game.player_mut(player).library = library;
    }
    Some(())
}
