//! Struggle for Sanity: "Target opponent reveals their hand. That player exiles a card from it, then you exile a
//! card from it. Repeat this process until all cards in that hand have been exiled. That player returns the cards
//! they exiled this way to their hand and puts the rest into their graveyard."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("StruggleForSanity.StruggleForSanityEffect", apply)];

/// Alternates choosing cards from the target opponent's revealed hand to exile, then returns the opponent's exiled
/// cards to their hand and puts the controller's exiled cards into the opponent's graveyard.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let src = cx.source_id();
    let Some(opp) = cx.player(0) else { return Some(()) };
    let hand = game.player(opp).hand.clone();
    if !hand.is_empty() {
        let zcc = game.obj(src).zcc;
        let revealed_cards = hand.iter().map(|&c| (c, Zone::Hand)).collect();
        game.revealed.push(crate::state::Revealed { source: src, zcc, paren: true, cards: revealed_cards });
    }
    let mut cards_left = hand;
    let mut exiled_by_opp = Vec::new();
    let mut exiled_by_you = Vec::new();
    let mut opponents_choice = true;
    while !cards_left.is_empty() {
        let chooser = if opponents_choice { opp } else { you };
        let picked = choose_cards(game, d, chooser, &cards_left, &cards_left, 1, 1, "a card to exile")?;
        if let Some(&card) = picked.first() {
            cards_left.retain(|&c| c != card);
            if opponents_choice {
                exiled_by_opp.push(card);
            } else {
                exiled_by_you.push(card);
            }
            game.move_to(card, Zone::Exile);
        }
        opponents_choice = !opponents_choice;
    }
    for card in exiled_by_opp {
        if game.obj(card).zone == Zone::Exile && !game.obj(card).token {
            game.move_to(card, Zone::Hand);
        }
    }
    for card in exiled_by_you {
        if game.obj(card).zone == Zone::Exile && !game.obj(card).token {
            game.move_to(card, Zone::Graveyard);
        }
    }
    Some(())
}
