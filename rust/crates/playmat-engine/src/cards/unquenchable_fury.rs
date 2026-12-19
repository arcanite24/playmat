//! Unquenchable Fury: "Enchanted creature has 'Whenever this creature attacks, it deals X damage to defending
//! player, where X is the number of cards in their hand.'"

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("UnquenchableFury.UnquenchableFuryEffect", apply)];

/// Deals damage from the attacking creature equal to the number of cards in the defending player's hand.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(player) = cx.player(0) else {
        return Some(());
    };
    let amount = game.player(player).hand.len() as i32;
    if amount > 0 {
        deal_damage(game, cx.source_id(), Target::Player(player), amount, false);
    }
    Some(())
}
