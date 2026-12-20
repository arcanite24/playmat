//! Sadistic Augermage: "When Sadistic Augermage dies, each player puts a card from their hand on top of their
//! library."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("SadisticAugermage.WidespreadPanicEffect", apply)];

/// In turn order starting with the controller, each player with cards in hand puts one on top of their library.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let seats = game.seats();
    let rule = item_rule(game, cx.item);
    for i in 0..seats {
        let p = (you + i) % seats;
        if game.player(p).lost {
            continue;
        }
        let hand = game.player(p).hand.clone();
        if hand.is_empty() {
            continue;
        }
        let chosen = choose_cards(game, d, p, &hand, &hand, 1, 1, &rule)?;
        if let Some(card) = chosen.first().copied() {
            to_library(game, card, true);
        }
    }
    Some(())
}
