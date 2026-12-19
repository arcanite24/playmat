//! Shocker: "Whenever Shocker deals damage to a player, that player discards all the cards in their hand, then draws
//! that many cards."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("Shocker.ShockerEffect", apply)];

/// Target player discards every card in their hand and then draws that many cards.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(target) = cx.player(0) else { return Some(()) };
    let hand = game.player(target).hand.clone();
    let mut count = 0usize;
    for c in hand {
        if game.obj(c).zone == Zone::Hand {
            discard_card(game, target, c);
            count += 1;
        }
    }
    draw(game, target, count);
    Some(())
}
