//! Murder of Crows: "Flying. Whenever another creature dies, you may draw a card. If you do, discard a card."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("MurderOfCrows.MurderOfCrowsEffect", apply)];

/// Optionally draws a card; if a card was actually drawn, discards a card.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    if !choose_use(game, d, you, "Draw a card? If you do, discard a card.")? {
        return Some(());
    }
    let before = game.player(you).drawn;
    dredge_or_draw(game, d, you, 1);
    if d.stopped() {
        return None;
    }
    if game.player(you).drawn > before {
        discard(game, d, you, 1);
        if d.stopped() {
            return None;
        }
    }
    Some(())
}
