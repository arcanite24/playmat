//! Vault 12: The Necropolis: X is the total number of rad counters among players.

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::value("Vault12TheNecropolis.Vault12TheNecropolisValue", total_rad_counters),
];

fn total_rad_counters(game: &Game, _you: Seat, _src: ObjId, _x: i32) -> i32 {
    (0..game.seats())
        .filter(|&seat| !game.player(seat).lost)
        .flat_map(|seat| game.player(seat).counters.iter())
        .filter(|(name, _)| name == "rad")
        .map(|(_, count)| *count)
        .sum()
}
