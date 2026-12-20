//! Telling Time: "Look at the top three cards of your library. Put one of those cards into your hand, one on top
//! of your library, and one on the bottom of your library."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("TellingTime.TellingTimeEffect", apply)];

/// Looks at the top three cards of the controller's library, putting one into hand, one on top, and the rest on the
/// bottom in a random order.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let mut cards: Vec<ObjId> = game.player(you).library.iter().take(3).copied().collect();
    if cards.is_empty() {
        return Some(());
    }
    game.looked_at.push(crate::state::LookedAt {
        viewer: you,
        source: cx.source.0,
        zcc: cx.source.1,
        bare: false,
        cards: cards.clone(),
    });
    if let Some(card) = pick_card(game, d, you, &cards, "card to put in your hand")? {
        game.move_to(card, Zone::Hand);
        cards.retain(|c| *c != card);
    }
    if cards.is_empty() {
        return Some(());
    }
    if let Some(card) = pick_card(game, d, you, &cards, "card to put on top of your library")? {
        to_library(game, card, true);
        cards.retain(|c| *c != card);
    }
    if !cards.is_empty() && !put_on_library(game, d, you, &cards, false, false) {
        return None;
    }
    Some(())
}

/// Picks one card from `cards`; auto-picks when only a single card remains.
fn pick_card(
    game: &mut Game,
    d: &mut dyn Decider,
    you: Seat,
    cards: &[ObjId],
    message: &str,
) -> Option<Option<ObjId>> {
    if cards.is_empty() {
        return Some(None);
    }
    if cards.len() == 1 {
        return Some(Some(cards[0]));
    }
    let chosen = choose_cards(game, d, you, cards, cards, 1, 1, message)?;
    Some(chosen.first().copied())
}
