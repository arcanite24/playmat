//! Rishadan Pawnshop: "{2}, {T}: Shuffle target nontoken permanent you control into its owner's library."

use super::*;

pub const HANDLERS: &[Handler] =
    &[Handler::effect("RishadanPawnshop.RishadanPawnshopShuffleIntoLibraryEffect", apply)];

/// Puts the target nontoken permanent on top of its owner's library and shuffles that library.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(perm) = cx.obj(0) else { return Some(()) };
    if game.obj(perm).zone != Zone::Battlefield {
        return Some(());
    }
    let owner = game.obj(perm).owner;
    to_library(game, perm, true);
    let mut library = std::mem::take(&mut game.player_mut(owner).library);
    game.rng.shuffle(&mut library);
    game.player_mut(owner).library = library;
    Some(())
}
