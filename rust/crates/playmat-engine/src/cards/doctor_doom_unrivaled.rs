//! Doctor Doom, Unrivaled: "{T}: You draw a card and lose 1 life. Then if your library has no cards in it, you win
//! the game."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("DoctorDoomUnrivaled.DoctorDoomUnrivaledEffect", apply)];

/// If the controller's library has no cards in it, that player wins the game.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    if game.player(you).library.is_empty() {
        win_game(game, you);
    }
    Some(())
}
