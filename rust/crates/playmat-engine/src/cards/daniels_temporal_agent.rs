//! Daniels, Temporal Agent: "{2}, Put this card from your graveyard on the bottom of your library: You gain 2 life."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::pay_cost(
    "DanielsTemporalAgent.DanielsTemporalAgentCost",
    can_pay,
    pay,
)];

fn can_pay(game: &Game, cx: &PayCostCx) -> bool {
    cx.seat < game.seats() && game.player(cx.seat).graveyard.contains(&cx.source)
}

fn pay(game: &mut Game, _d: &mut dyn Decider, cx: &PayCostCx) -> Option<bool> {
    if !can_pay(game, cx) {
        return Some(false);
    }
    game.move_to(cx.source, Zone::Library);
    Some(true)
}
