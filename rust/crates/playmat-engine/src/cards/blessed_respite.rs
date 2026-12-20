//! Blessed Respite: "Target player shuffles their graveyard into their library. Prevent all combat damage that would be
//! dealt this turn."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("BlessedRespite.BlessedRespiteEffect", apply)];

fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(target) = cx.player(0) else { return Some(()) };
    if game.player(target).lost {
        return Some(());
    }
    let gy = game.player(target).graveyard.clone();
    for c in gy {
        to_library(game, c, true);
    }
    let mut library = game.player(target).library.clone();
    game.rng.shuffle(&mut library);
    game.player_mut(target).library = library;
    Some(())
}
