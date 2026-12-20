//! Rise // Fall (Fall): "Target player reveals two cards at random from their hand, then discards each nonland card
//! revealed this way."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("RiseFall.FallEffect", apply)];

/// Reveals up to two distinct random cards from the targeted player's hand and discards each nonland card among them.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(target_player) = cx.player(0) else {
        return Some(());
    };
    let hand: Vec<ObjId> = game.player(target_player).hand.clone();
    if hand.is_empty() {
        return Some(());
    }
    let first_idx = if hand.len() > 1 { game.rng.next_int_bound(hand.len() as i32) as usize } else { 0 };
    let first = hand[first_idx];
    let mut chosen = vec![first];
    if hand.len() > 1 {
        let second = loop {
            let idx = game.rng.next_int_bound(hand.len() as i32) as usize;
            let c = hand[idx];
            if c != first {
                break c;
            }
        };
        chosen.push(second);
    }
    let zcc = game.obj(cx.source_id()).zcc;
    game.revealed.push(crate::state::Revealed {
        source: cx.source_id(),
        zcc,
        paren: false,
        cards: chosen.iter().map(|c| (*c, Zone::Hand)).collect(),
    });
    for card in chosen {
        if game.obj(card).zone == Zone::Hand && !game.has_type(card, CardType::Land) {
            discard_card(game, target_player, card);
        }
    }
    Some(())
}
