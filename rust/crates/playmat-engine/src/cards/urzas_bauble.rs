//! Urza's Bauble: "{T}, Sacrifice Urza's Bauble: Look at a card at random in target player's hand. You draw a card at
//! the beginning of the next turn's upkeep."

use super::*;
use crate::state::LookedAt;

pub const HANDLERS: &[Handler] = &[Handler::effect("UrzasBauble.LookAtRandomCardEffect", apply)];

/// Reveals one random card from target player's hand privately to the controller.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(target) = cx.player(0) else {
        return Some(());
    };
    let hand = game.player(target).hand.clone();
    if hand.is_empty() {
        return Some(());
    }
    let idx = if hand.len() < 2 {
        0
    } else {
        game.rng.next_int_bound(hand.len() as i32) as usize
    };
    let card = hand[idx];
    let (source, zcc) = cx.source;
    game.looked_at.push(LookedAt {
        viewer: cx.controller(),
        source,
        zcc,
        bare: false,
        cards: vec![card],
    });
    Some(())
}
