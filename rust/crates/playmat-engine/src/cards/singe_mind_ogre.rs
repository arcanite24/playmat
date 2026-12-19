//! Singe-Mind Ogre: "When Singe-Mind Ogre enters, target player reveals a card at random from their hand, then
//! loses life equal to that card's mana value."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("SingeMindOgre.SingeMindOgreEffect", apply)];

/// Picks a random card from the target player's hand, reveals it, and causes that player to lose life equal to its
/// mana value.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(target_player) = cx.player(0) else {
        return Some(());
    };
    let hand = game.player(target_player).hand.clone();
    if hand.is_empty() {
        return Some(());
    }
    let idx = if hand.len() > 1 { game.rng.next_int_bound(hand.len() as i32) as usize } else { 0 };
    let card = hand[idx];
    let src = cx.source_id();
    let zcc = game.obj(src).zcc;
    game.revealed.push(crate::state::Revealed {
        source: src,
        zcc,
        paren: false,
        cards: vec![(card, Zone::Hand)],
    });
    let mv = game.obj(card).def.mana_value() as i32;
    lose_life_by(game, target_player, mv, Some(src), false);
    Some(())
}
