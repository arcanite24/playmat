//! Psychic Vortex: "Cumulative upkeep--Draw a card."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::pay_cost("PsychicVortex.PsychicVortexCost", can_pay, pay)];

fn can_pay(_: &Game, _: &PayCostCx) -> bool {
    true
}

fn pay(game: &mut Game, _: &mut dyn Decider, cx: &PayCostCx) -> Option<bool> {
    draw(game, cx.seat, 1);
    Some(true)
}
