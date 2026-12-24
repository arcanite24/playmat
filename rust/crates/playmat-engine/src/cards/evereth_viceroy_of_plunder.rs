//! Evereth, Viceroy of Plunder: whether the sacrificed permanent was a Treasure.

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::condition("EverethViceroyOfPlunderCondition", sacrificed_treasure)];

fn sacrificed_treasure(game: &Game, _you: Seat, _source: ObjId) -> bool {
    game.resolving_item.as_ref().is_some_and(|item| item.sacrificed.iter().any(|&id| game.has_subtype(id, "Treasure")))
}
