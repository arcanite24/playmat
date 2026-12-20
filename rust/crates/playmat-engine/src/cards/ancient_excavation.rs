//! Ancient Excavation: "Draw cards equal to the number of cards in your hand, then discard a card for each card
//! drawn this way."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("AncientExcavation.AncientExcavationEffect", apply)];

/// Draws cards equal to the controller's hand size, then discards as many cards as were actually drawn.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let amount = game.player(you).hand.len();
    let before = game.player(you).drawn;
    draw(game, you, amount);
    let drawn = game.player(you).drawn.saturating_sub(before) as i32;
    if drawn > 0 {
        discard(game, d, you, drawn);
        if d.stopped() {
            return None;
        }
    }
    Some(())
}
