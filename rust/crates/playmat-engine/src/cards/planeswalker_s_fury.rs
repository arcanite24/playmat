//! Planeswalker's Fury: "{3}{R}: Target opponent reveals a card at random from their hand. Planeswalker's Fury
//! deals damage equal to that card's mana value to that player. Activate only as a sorcery."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("PlaneswalkersFury.PlaneswalkersFuryEffect", apply)];

/// Reveals a random card from the target opponent's hand and deals damage equal to its mana value to that player.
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
    deal_damage(game, cx.source_id(), Target::Player(opponent), mv, false);
    Some(())
}
