//! Dementia Sliver: "All Slivers have '{T}: Choose a card name. Target opponent reveals a card at random from their
//! hand. If that card has the chosen name, that player discards it. Activate only during your turn.'"

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("DementiaSliver.DementiaSliverEffect", apply)];

fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(opponent) = cx.player(0) else { return Some(()) };
    let Some(name) = game.obj(cx.source_id()).chosen_name.clone().filter(|n| !n.is_empty()) else {
        return Some(());
    };
    let hand = game.player(opponent).hand.clone();
    if hand.is_empty() {
        return Some(());
    }
    let idx = game.rng.next_int_bound(hand.len() as i32) as usize;
    let card = hand[idx];
    let zcc = game.obj(cx.source_id()).zcc;
    game.revealed.push(crate::state::Revealed {
        source: cx.source_id(),
        zcc,
        paren: true,
        cards: vec![(card, Zone::Hand)],
    });
    if game.obj(card).name() == name && game.obj(card).zone == Zone::Hand {
        discard_card(game, opponent, card);
        game.discarded_cards();
    }
    Some(())
}
