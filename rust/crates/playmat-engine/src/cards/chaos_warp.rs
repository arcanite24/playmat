//! Chaos Warp: "The owner of target permanent shuffles it into their library..."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("ChaosWarp.ChaosWarpShuffleIntoLibraryEffect", apply)];

fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(perm) = cx.obj(0) else { return Some(()) };
    if game.obj(perm).zone != Zone::Battlefield {
        return Some(());
    }
    let owner = game.obj(perm).owner;
    to_library(game, perm, true);
    let mut library = game.player(owner).library.clone();
    game.rng.shuffle(&mut library);
    game.player_mut(owner).library = library;
    Some(())
}
