//! Goblin Secret Agent: "First strike. At the beginning of your upkeep, reveal a card from your hand at random."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("GoblinSecretAgent.GoblinSecretAgentEffect", apply)];

/// Reveals a random card from the controller's hand, if any.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let hand = game.player(you).hand.clone();
    if hand.is_empty() {
        return Some(());
    }
    let idx = if hand.len() > 1 { game.rng.next_int_bound(hand.len() as i32) as usize } else { 0 };
    let card = hand[idx];
    let src = cx.source_id();
    let zcc = game.obj(src).zcc;
    game.revealed.push(crate::state::Revealed { source: src, zcc, paren: false, cards: vec![(card, Zone::Hand)] });
    Some(())
}
