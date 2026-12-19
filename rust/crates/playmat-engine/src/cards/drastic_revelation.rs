//! Drastic Revelation: "Discard your hand. Draw seven cards, then discard three cards at random."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("DrasticRevelation.DrasticRevelationEffect", apply)];

/// Discards the controller's hand, draws seven cards, then discards three cards at random.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let hand = game.player(you).hand.clone();
    for c in &hand {
        discard_card(game, you, *c);
    }
    if !hand.is_empty() {
        game.discarded_cards();
    }
    dredge_or_draw(game, d, you, 7);
    if d.stopped() {
        return None;
    }
    discard_at_random(game, you, 3);
    Some(())
}
