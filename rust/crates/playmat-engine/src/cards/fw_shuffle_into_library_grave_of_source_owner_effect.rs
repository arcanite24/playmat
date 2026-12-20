//! `ShuffleIntoLibraryGraveOfSourceOwnerEffect`: "its owner shuffles their graveyard into their library"
//! (Emrakul, the Aeons Torn; Kozilek, Butcher of Truth; Ulamog, the Infinite Gyre).

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("ShuffleIntoLibraryGraveOfSourceOwnerEffect", apply)];

fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let owner = game.obj(cx.source_id()).owner;
    for c in game.player(owner).graveyard.clone() {
        to_library(game, c, true);
    }
    let mut library = game.player(owner).library.clone();
    game.rng.shuffle(&mut library);
    game.player_mut(owner).library = library;
    Some(())
}
