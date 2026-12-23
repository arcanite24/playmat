//! `LurkingJackalsStateTriggeredAbility`: when an opponent has 10 or less life, turn Lurking Jackals
//! into a 3/2 Hound creature.

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::trigger(
    "LurkingJackals.LurkingJackalsStateTriggeredAbility",
    "StateTriggeredAbility",
    opp_life_at_most_10,
)];

fn opp_life_at_most_10(game: &Game, item: &StackItem) -> bool {
    (0..game.seats())
        .filter(|&p| p != item.controller)
        .any(|opp| game.player(opp).life <= 10)
}
