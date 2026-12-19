//! Robber Fly: "Flying. Whenever Robber Fly becomes blocked, defending player discards all the cards in their hand,
//! then draws that many cards."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("RobberFly.DrawCardsDefendingPlayerEffect", apply)];

/// Defending player discards their hand, then draws that many cards.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(def) = cx.player(0) else { return Some(()) };
    let hand = game.player(def).hand.clone();
    let count = hand.len();
    for c in hand {
        discard_card(game, def, c);
    }
    if count > 0 {
        game.discarded_cards();
    }
    draw(game, def, count);
    Some(())
}
