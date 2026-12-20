//! Morality Shift: "Exchange your graveyard and library. Then shuffle your library."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("MoralityShift.MoralityShiftEffect", apply)];

/// Moves all cards from your graveyard to your library, all previously in your library to your graveyard, then shuffles
/// your library.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let old_library = game.player(you).library.clone();
    let old_graveyard = game.player(you).graveyard.clone();
    for c in old_graveyard {
        to_library(game, c, true);
    }
    for c in old_library {
        game.move_to(c, Zone::Graveyard);
    }
    let mut library = std::mem::take(&mut game.player_mut(you).library);
    game.rng.shuffle(&mut library);
    game.player_mut(you).library = library;
    Some(())
}
