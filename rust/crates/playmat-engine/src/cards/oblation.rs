//! Oblation: "The owner of target nonland permanent shuffles it into their library, then draws two cards."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("Oblation.OblationEffect", apply)];

/// Moves the targeted permanent onto the top of its owner's library, shuffles that library, and has its owner draw two
/// cards.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(perm) = cx.obj(0) else { return Some(()) };
    if game.obj(perm).zone != Zone::Battlefield {
        return Some(());
    }
    let owner = game.obj(perm).owner;
    if game.player(owner).lost {
        return Some(());
    }
    to_library(game, perm, true);
    let mut library = std::mem::take(&mut game.player_mut(owner).library);
    game.rng.shuffle(&mut library);
    game.player_mut(owner).library = library;
    draw(game, owner, 2);
    Some(())
}
