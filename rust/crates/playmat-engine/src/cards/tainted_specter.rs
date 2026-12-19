//! Tainted Specter: "{1}{B}{B}, {T}: Target player discards a card unless they put a card from their hand on top of
//! their library. If that player discards a card this way, this creature deals 1 damage to each creature and each
//! player. Activate only as a sorcery."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("TaintedSpecter.TaintedSpecterEffect", apply)];

/// Target player chooses to discard a card (causing 1 damage to each creature and each player) or put a card from
/// their hand on top of their library.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(target_player) = cx.player(0) else { return Some(()) };
    if game.player(target_player).hand.is_empty() {
        return Some(());
    }
    let message = "Discard a card, or put a card from your hand on top of your library?";
    if choose_use(game, d, target_player, message)? {
        let discarded = discard(game, d, target_player, 1);
        if d.stopped() {
            return None;
        }
        if !discarded.is_empty() {
            let src = cx.source_id();
            for o in game.battlefield.iter().copied().collect::<Vec<_>>() {
                if game.has_type(o, CardType::Creature) {
                    deal_damage(game, src, Target::Obj(o), 1, false);
                }
            }
            for s in 0..game.seats() {
                deal_damage(game, src, Target::Player(s), 1, false);
            }
        }
    } else {
        let hand = game.player(target_player).hand.clone();
        let chosen = choose_cards(game, d, target_player, &hand, &hand, 1, 1, "")?;
        if let Some(&card) = chosen.first() {
            to_library(game, card, true);
        }
    }
    Some(())
}
