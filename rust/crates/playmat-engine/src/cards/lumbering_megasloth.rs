//! Lumbering Megasloth: "This spell costs {1} less to cast for each counter among players and permanents. Trample.
//! Lumbering Megasloth enters tapped."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::value(
    "LumberingMegasloth.LumberingMegaslothValue",
    total_counters,
)];

/// Counts all counters on active permanents on the battlefield plus all counters on players.
fn total_counters(game: &Game, _you: Seat, _source: ObjId, _x: i32) -> i32 {
    let on_permanents: i32 = game
        .battlefield
        .iter()
        .filter(|&&id| !game.obj(id).phased_out)
        .flat_map(|&id| game.obj(id).counters.iter())
        .map(|(_, n)| (*n).max(0))
        .sum();
    let on_players: i32 = (0..game.seats())
        .flat_map(|s| game.player(s).counters.iter())
        .map(|(_, n)| (*n).max(0))
        .sum();
    on_permanents + on_players
}
