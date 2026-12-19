//! Monomania: "Target player chooses a card in their hand and discards the rest."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("Monomania.MonomaniaEffect", apply)];

/// Target player chooses one card in their hand to keep, then discards all other cards in their hand.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(p) = cx.player(0) else { return Some(()) };
    let hand = game.player(p).hand.clone();
    if hand.is_empty() {
        return Some(());
    }
    let kept = choose_cards(game, d, p, &hand, &hand, 1, 1, &item_rule(game, cx.item))?;
    let to_discard: Vec<ObjId> = hand.into_iter().filter(|c| !kept.contains(c)).collect();
    for c in &to_discard {
        discard_card(game, p, *c);
    }
    if !to_discard.is_empty() {
        game.discarded_cards();
    }
    Some(())
}
