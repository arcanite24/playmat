//! Balance of Power: "If target opponent has more cards in hand than you, draw cards equal to the difference."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("BalanceOfPower.BalanceOfPowerEffect", apply)];

/// If the target opponent has more cards in hand than the controller, draws the difference.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let Some(opponent) = cx.player(0) else { return Some(()) };
    let opp_hand = game.player(opponent).hand.len();
    let your_hand = game.player(you).hand.len();
    if opp_hand > your_hand {
        draw(game, you, opp_hand - your_hand);
    }
    Some(())
}
