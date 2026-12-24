//! Homarid: "Whenever there are four or more tide counters on Homarid, remove all tide counters from it."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::trigger(
    "Homarid.HomaridTriggeredAbility",
    "StateTriggeredAbility",
    four_or_more_tide,
)];

fn four_or_more_tide(game: &Game, item: &StackItem) -> bool {
    game.obj(item.card).zone == Zone::Battlefield && game.obj(item.card).counter("tide") >= 4
}
