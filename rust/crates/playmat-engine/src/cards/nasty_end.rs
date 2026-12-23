//! Nasty End: "As an additional cost to cast this spell, sacrifice a creature. Draw two cards. If the sacrificed
//! creature was legendary, draw three cards instead."

use super::*;

pub const HANDLERS: &[Handler] =
    &[Handler::condition("NastyEnd.NastyEndCondition", sacrificed_legendary)];

fn sacrificed_legendary(game: &Game, _you: Seat, source: ObjId) -> bool {
    game.resolving_item.as_ref().is_some_and(|item| {
        item.card == source && item.sacrificed.iter().any(|&id| game.has_supertype(id, "LEGENDARY"))
    })
}
