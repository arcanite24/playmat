//! Naktamun Lorespinner: "At the beginning of your upkeep, if a player has one or fewer cards in hand, this
//! creature becomes prepared." (`NaktamunLorespinnerCondition`)

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::condition(
    "NaktamunLorespinner.NaktamunLorespinnerCondition",
    player_has_one_or_fewer,
)];

fn player_has_one_or_fewer(game: &Game, _you: Seat, _source: ObjId) -> bool {
    (0..game.seats()).any(|p| !game.player(p).lost && game.player(p).hand.len() <= 1)
}
