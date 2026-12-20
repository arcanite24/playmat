//! Citystalker Connoisseur: "When Citystalker Connoisseur enters the battlefield, target opponent discards a card
//! with the greatest mana value among cards in their hand. Create a Blood token."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("CitystalkerConnoisseur.CitystalkerConnoisseurEffect", apply)];

/// Makes the targeted opponent discard a card with the greatest mana value among cards in their hand.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(target) = cx.player(0) else { return Some(()) };
    let hand = game.player(target).hand.clone();
    if hand.is_empty() {
        return Some(());
    }
    let to_discard = if hand.len() == 1 {
        hand[0]
    } else {
        let max_mv = hand.iter().map(|&c| game.obj(c).def.mana_value()).max().unwrap_or(0);
        let max_cards: Vec<ObjId> =
            hand.iter().copied().filter(|&c| game.obj(c).def.mana_value() == max_mv).collect();
        if max_cards.len() == 1 {
            max_cards[0]
        } else {
            let msg = "Discard a card with the greatest mana value among cards in your hand";
            game.set_card_prompt(msg, &max_cards);
            let picked = choose_cards(game, d, target, &max_cards, &max_cards, 1, 1, "discard");
            game.card_prompt = None;
            let picked = picked?;
            let Some(&c) = picked.first() else { return Some(()) };
            c
        }
    };
    if game.obj(to_discard).zone == Zone::Hand {
        discard_card(game, target, to_discard);
        game.discarded_cards();
    }
    Some(())
}
