//! Veiling Oddity: "Suspend 4-{1}{U}. When the last time counter is removed from Veiling Oddity while it's exiled,
//! creatures are unblockable this turn."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::trigger(
    "VeilingOddity.VeilingOddityTriggeredAbility",
    "new CounterRemovedFromSourceWhileExiledTriggeredAbility(CounterType.TIME, new CantBeBlockedAllEffect(StaticFilters.FILTER_PERMANENT_CREATURES, Duration.EndOfTurn))",
    last_time_counter,
)];

/// Only triggers when the last time counter is removed while the card is in exile.
fn last_time_counter(game: &Game, item: &StackItem) -> bool {
    if game
        .resolving_item
        .as_ref()
        .is_some_and(|r| r.card == item.card && r.ability == item.ability)
    {
        return true;
    }
    let o = game.obj(item.card);
    o.zone == Zone::Exile && o.counter("time") == 0
}
