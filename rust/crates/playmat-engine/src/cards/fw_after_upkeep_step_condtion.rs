//! `AfterUpkeepStepCondtion`: true when the current turn step is after the upkeep step.

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::condition("AfterUpkeepStepCondtion", after_upkeep_step)];

fn after_upkeep_step(game: &Game, _you: Seat, _source: ObjId) -> bool {
    game.step.is_some_and(|s| s > Step::Upkeep)
}
