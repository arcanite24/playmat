//! Thought Gorger: "Trample. When Thought Gorger enters, put a +1/+1 counter on it for each card in your hand. If you
//! do, discard your hand. When Thought Gorger leaves the battlefield, draw a card for each +1/+1 counter on it."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("ThoughtGorger.ThoughtGorgerEffectEnters", apply)];

/// Puts one +1/+1 counter on Thought Gorger for each card in its controller's hand; if at least one counter was added,
/// the controller discards their hand.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    if !cx.source_on_battlefield(game) {
        return Some(());
    }
    let you = cx.controller();
    let hand = game.player(you).hand.clone();
    if hand.is_empty() {
        return Some(());
    }
    let added = add_counters_by(game, cx.source_id(), "+1/+1", hand.len() as i32, Some(you));
    if added > 0 {
        for card in hand {
            if game.obj(card).zone == Zone::Hand {
                discard_card(game, you, card);
            }
        }
    }
    Some(())
}
