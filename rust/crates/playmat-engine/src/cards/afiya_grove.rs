//! Afiya Grove: "Afiya Grove enters the battlefield with three +1/+1 counters on it.
//! At the beginning of your upkeep, move a +1/+1 counter from Afiya Grove onto target creature.
//! When Afiya Grove has no +1/+1 counters on it, sacrifice it."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::trigger(
    "AfiyaGrove.AfiyaGroveNoCountersAbility",
    "StateTriggeredAbility",
    no_p1p1_counters,
)];

fn no_p1p1_counters(game: &Game, item: &StackItem) -> bool {
    let source = game.obj(item.card);
    source.zone == Zone::Battlefield && source.counter("+1/+1") == 0
}
