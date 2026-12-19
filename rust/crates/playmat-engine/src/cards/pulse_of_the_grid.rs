//! Pulse of the Grid: "Draw two cards, then discard a card. Then if an opponent has more cards in hand than you,
//! return Pulse of the Grid to its owner's hand."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("PulseOfTheGrid.PulseOfTheGridReturnToHandEffect", apply)];

/// Returns this spell to its owner's hand if any living player in range has more cards in hand than the controller.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let my_hand = game.player(you).hand.len();
    let more = (0..game.seats()).any(|p| !game.player(p).lost && game.player(p).hand.len() > my_hand);
    if more {
        let src = cx.source_id();
        if game.obj(src).zone == Zone::Stack {
            game.move_to(src, Zone::Hand);
        }
    }
    Some(())
}
