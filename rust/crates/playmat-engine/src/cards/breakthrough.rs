//! Breakthrough: "Draw four cards, then choose X cards in your hand and discard the rest."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("Breakthrough.BreakthroughEffect", apply)];

/// Keeps X cards from the controller's hand (chosen if X is between 1 and hand size - 1) and discards the rest.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let keep = cx.item.x.max(0) as usize;
    let hand = game.player(you).hand.clone();
    if keep == 0 {
        if !hand.is_empty() {
            for c in hand {
                discard_card(game, you, c);
            }
            game.discarded_cards();
        }
    } else if keep < hand.len() {
        let kept = choose_cards(game, d, you, &hand, &hand, keep, keep, "to keep")?;
        let mut discarded = false;
        for c in hand {
            if !kept.contains(&c) {
                discard_card(game, you, c);
                discarded = true;
            }
        }
        if discarded {
            game.discarded_cards();
        }
    }
    Some(())
}
