//! `CommanderCastCountValue`: the number of times you have cast a commander from the command zone this game.

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::value("CommanderCastCountValue", commander_cast_count)];

fn commander_cast_count(game: &Game, you: Seat, _source: ObjId, _x: i32) -> i32 {
    let casts: u32 = game.player(you).commander_casts.iter().map(|(_, n)| *n).sum();
    casts as i32
}
