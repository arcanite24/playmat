//! Riftsweeper: "When Riftsweeper enters, choose target face-up exiled card. Its owner shuffles it into their
//! library."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("Riftsweeper.RiftsweeperEffect", apply)];

/// Clears all counters from the targeted exiled card and has its owner shuffle it into their library.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(card) = cx.obj(0) else {
        return Some(());
    };
    game.obj_mut(card).counters.clear();
    let owner = game.obj(card).owner;
    if game.obj(card).zone != Zone::Exile {
        return Some(());
    }
    to_library(game, card, true);
    if game.obj(card).zone == Zone::Library {
        let mut library = std::mem::take(&mut game.player_mut(owner).library);
        game.rng.shuffle(&mut library);
        game.player_mut(owner).library = library;
    }
    Some(())
}
