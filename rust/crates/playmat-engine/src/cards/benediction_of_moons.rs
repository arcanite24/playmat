//! Benediction of Moons gains life equal to the number of players.

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::value("PlayerCount", player_count)];

fn player_count(game: &Game, _you: Seat, _source: ObjId, _x: i32) -> i32 {
    game.seats() as i32
}
