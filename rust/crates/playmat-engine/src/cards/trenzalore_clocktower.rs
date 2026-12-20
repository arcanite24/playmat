//! Trenzalore Clocktower: "{1}{U}, {T}, Remove twelve time counters from Trenzalore Clocktower and exile it: Shuffle
//! your graveyard and hand into your library, then draw seven cards. Activate only if you control a Time Lord."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("TrenzaloreClocktower.TrenzaloreClocktowerEffect", apply)];

/// Moves all cards from the controller's graveyard and hand to their library, then shuffles it.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let graveyard = game.player(you).graveyard.clone();
    let hand = game.player(you).hand.clone();
    for c in graveyard {
        to_library(game, c, true);
    }
    for c in hand {
        to_library(game, c, true);
    }
    let mut library = std::mem::take(&mut game.player_mut(you).library);
    game.rng.shuffle(&mut library);
    game.player_mut(you).library = library;
    Some(())
}
