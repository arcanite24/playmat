//! Ivory Tower: "At the beginning of your upkeep, you gain X life, where X is the number of cards in your hand minus
//! 4."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("IvoryTower.IvoryTowerEffect", apply)];

/// Grants the controller life equal to the number of cards in their hand minus 4 (if positive).
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let amount = game.player(you).hand.len() as i32 - 4;
    if amount > 0 {
        gain_life(game, you, amount);
    }
    Some(())
}
