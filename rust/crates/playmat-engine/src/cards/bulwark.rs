//! Bulwark: "At the beginning of your upkeep, Bulwark deals X damage to target opponent, where X is the number of
//! cards in your hand minus the number of cards in that player's hand."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("Bulwark.BulwarkDamageEffect", apply)];

/// Deals damage equal to controller's hand size minus target opponent's hand size, if positive.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(opponent) = cx.player(0) else { return Some(()) };
    let controller = cx.controller();
    let amount = game.player(controller).hand.len() as i32 - game.player(opponent).hand.len() as i32;
    if amount > 0 {
        deal_damage(game, cx.source_id(), Target::Player(opponent), amount, false);
    }
    Some(())
}
