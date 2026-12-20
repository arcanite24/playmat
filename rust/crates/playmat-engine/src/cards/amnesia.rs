//! Amnesia: "Target player reveals their hand and discards all nonland cards."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("Amnesia.AmnesiaEffect", apply)];

/// Reveals target player's hand, then discards every nonland card in it.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(p) = cx.player(0) else { return Some(()) };
    let hand = game.player(p).hand.clone();
    if !hand.is_empty() {
        let zcc = game.obj(cx.source_id()).zcc;
        let cards = hand.iter().map(|c| (*c, Zone::Hand)).collect();
        game.revealed.push(crate::state::Revealed { source: cx.source_id(), zcc, paren: false, cards });
    }
    let to_discard: Vec<ObjId> = hand.into_iter().filter(|&c| !game.has_type(c, CardType::Land)).collect();
    if !to_discard.is_empty() {
        for c in to_discard {
            discard_card(game, p, c);
        }
        game.discarded_cards();
    }
    Some(())
}
