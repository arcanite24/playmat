//! Viseling: "At the beginning of each opponent's upkeep, Viseling deals X damage to that player, where X is the number
//! of cards in their hand minus 4."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("Viseling.ViselingEffect", apply)];

/// Deals damage to the upkeep opponent equal to their hand size minus 4, if positive.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(opp) = cx.player(0).or(game.active) else { return Some(()) };
    let x = game.player(opp).hand.len() as i32 - 4;
    if x > 0 {
        deal_damage(game, cx.source_id(), Target::Player(opp), x, false);
    }
    Some(())
}
