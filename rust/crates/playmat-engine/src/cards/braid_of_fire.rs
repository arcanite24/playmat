//! Braid of Fire: "Cumulative upkeep: Add {R}."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::pay_cost("BraidOfFire.BraidOfFireCost", can_pay, pay)];

/// Always payable while the controller exists.
fn can_pay(_game: &Game, _cx: &PayCostCx) -> bool {
    true
}

/// Adds {R} to the controller's mana pool.
fn pay(game: &mut Game, _d: &mut dyn Decider, cx: &PayCostCx) -> Option<bool> {
    game.player_mut(cx.seat).mana_pool.colored[Color::R.index()] += 1;
    game.player_mut(cx.seat).sync_pool_units();
    Some(true)
}
