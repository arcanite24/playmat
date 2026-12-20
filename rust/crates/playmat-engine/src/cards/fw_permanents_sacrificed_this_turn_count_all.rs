//! `PermanentsSacrificedThisTurnCount.ALL`: total number of permanents sacrificed by all players this turn
//! (`PermanentsSacrificedWatcher`).

use super::*;

pub const HANDLERS: &[Handler] =
    &[Handler::value("PermanentsSacrificedThisTurnCount.ALL", permanents_sacrificed_this_turn_all)];

fn permanents_sacrificed_this_turn_all(game: &Game, _you: Seat, _source: ObjId, _x: i32) -> i32 {
    game.watch.sacrificed.len() as i32
}
