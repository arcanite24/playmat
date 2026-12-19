//! Cabal Therapist: "Menace. At the beginning of your precombat main phase, you may sacrifice a creature. When you
//! do, choose a nonland card name, then target player reveals their hand and discards all cards with that name."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("CabalTherapist.CabalTherapistDiscardEffect", apply)];

/// Reveals target player's hand and makes them discard every card with the name chosen by ChooseACardNameEffect.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(p) = cx.player(0) else {
        return Some(());
    };
    let Some((_, card_name)) = game.names_chosen.iter().rev().find(|(o, _)| *o == cx.source_id()) else {
        return Some(());
    };
    let card_name = card_name.clone();
    let hand = game.player(p).hand.clone();
    if !hand.is_empty() {
        let src = cx.source_id();
        let zcc = game.obj(src).zcc;
        let cards = hand.iter().map(|&c| (c, Zone::Hand)).collect();
        game.revealed.push(crate::state::Revealed { source: src, zcc, paren: false, cards });
    }
    let to_discard: Vec<ObjId> = hand
        .into_iter()
        .filter(|&c| game.obj(c).name() == card_name)
        .collect();
    for c in to_discard {
        if game.obj(c).zone == Zone::Hand {
            discard_card(game, p, c);
        }
    }
    game.discarded_cards();
    Some(())
}
