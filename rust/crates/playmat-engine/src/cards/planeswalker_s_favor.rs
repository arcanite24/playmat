//! Planeswalker's Favor: "{3}{G}: Target opponent reveals a card at random from their hand. Target creature gets
//! +X/+X until end of turn, where X is the revealed card's mana value."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("PlaneswalkersFavor.PlaneswalkersFavorEffect", apply)];

/// Reveals a random card from the target opponent's hand and boosts the target creature by +X/+X until end of turn,
/// where X is that card's mana value.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(opponent) = cx.player(0) else { return Some(()) };
    let hand = game.player(opponent).hand.clone();
    if hand.is_empty() {
        return Some(());
    }
    let idx = if hand.len() > 1 { game.rng.next_int_bound(hand.len() as i32) as usize } else { 0 };
    let card = hand[idx];
    let mv = game.obj(card).def.mana_value() as i32;
    let zcc = game.obj(cx.source_id()).zcc;
    game.revealed.push(crate::state::Revealed {
        source: cx.source_id(),
        zcc,
        paren: false,
        cards: vec![(card, Zone::Hand)],
    });
    if let Some(creature) = cx.obj(1) {
        if game.obj(creature).zone == Zone::Battlefield {
            boost(game, creature, mv, mv, Duration::EndOfTurn);
        }
    }
    Some(())
}
