//! Ignite Memories: "Target player reveals a card at random from their hand. Ignite Memories deals damage to that
//! player equal to that card's mana value. Storm."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("IgniteMemories.IgniteMemoriesEffect", apply)];

/// Target player reveals a random card from their hand, and this spell deals damage to them equal to its mana value.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(player) = cx.player(0) else { return Some(()) };
    let hand = game.player(player).hand.clone();
    if hand.is_empty() {
        return Some(());
    }
    let idx = if hand.len() > 1 { game.rng.next_int_bound(hand.len() as i32) as usize } else { 0 };
    let card = hand[idx];
    if log::kept(game) {
        game.revealed.push(crate::state::Revealed {
            source: cx.source_id(),
            zcc: cx.source.1,
            paren: false,
            cards: vec![(card, Zone::Hand)],
        });
    }
    let mv = game.obj(card).def.mana_value() as i32;
    deal_damage(game, cx.source_id(), Target::Player(player), mv, false);
    Some(())
}
