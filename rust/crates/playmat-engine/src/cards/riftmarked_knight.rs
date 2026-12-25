//! Riftmarked Knight: "When the last time counter is removed from Riftmarked Knight while it's exiled, create a 2/2
//! black Knight creature token with flanking, protection from white, and haste."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::trigger(
    "RiftmarkedKnight.RiftmarkedKnightTriggeredAbility",
    "new CounterRemovedFromSourceWhileExiledTriggeredAbility(CounterType.TIME, new CreateTokenEffect(new RiftmarkedKnightToken()), false)",
    last_time_counter,
)];

/// Triggers only when the time counter removed while exiled leaves 0 time counters on this card.
fn last_time_counter(game: &Game, item: &StackItem) -> bool {
    if game.resolving_item.as_ref().is_some_and(|r| r.card == item.card && r.ability == item.ability) {
        return true;
    }
    let o = game.obj(item.card);
    o.zone == Zone::Exile && o.counter("time") == 0
}
