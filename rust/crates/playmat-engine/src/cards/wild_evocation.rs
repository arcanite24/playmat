//! Wild Evocation: "At the beginning of each player's upkeep, that player reveals a card at random from their hand.
//! If it's a land card, the player puts it onto the battlefield. Otherwise, the player casts it without paying its mana
//! cost if able."

use super::*;
use crate::state::Revealed;

pub const HANDLERS: &[Handler] = &[Handler::effect("WildEvocation.WildEvocationEffect", apply)];

/// Reveals a random card from the upkeep player's hand; puts it onto the battlefield if it is a land, otherwise casts
/// it without paying its mana cost if able.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(player) = cx.player(0).or(game.active) else {
        return Some(());
    };
    let hand = game.player(player).hand.clone();
    if hand.is_empty() {
        return Some(());
    }
    let idx = if hand.len() > 1 {
        game.rng.next_int_bound(hand.len() as i32) as usize
    } else {
        0
    };
    let card = hand[idx];
    game.revealed.push(Revealed {
        source: cx.source_id(),
        zcc: cx.source.1,
        paren: false,
        cards: vec![(card, Zone::Hand)],
    });
    if game.has_type(card, CardType::Land) {
        enter_battlefield(game, d, card, player, false);
        if d.stopped() {
            return None;
        }
    } else {
        cast_free_face(game, d, player, card);
        if d.stopped() {
            return None;
        }
    }
    Some(())
}
