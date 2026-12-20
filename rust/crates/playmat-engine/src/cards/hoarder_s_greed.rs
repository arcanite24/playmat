//! Hoarder's Greed: "You lose 2 life and draw two cards, then clash with an opponent. If you win, repeat this
//! process."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("HoardersGreed.HoardersGreedEffect", apply)];

/// Loops losing 2 life, drawing two cards, and clashing until the controller loses a clash or can no longer respond.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let controller = cx.controller();
    loop {
        lose_life_by(game, controller, 2, Some(cx.source_id()), false);
        draw(game, controller, 2);
        if game.player(controller).lost {
            break;
        }
        let (won, _) = do_clash(game, d, controller, cx.source)?;
        if !won {
            break;
        }
    }
    Some(())
}
