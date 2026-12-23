//! `InstantAndSorceryCastThisTurn.YOU`: number of instant and sorcery spells the controller has cast
//! this turn (Lock and Load).

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::value("InstantAndSorceryCastThisTurn.YOU", value)];

fn value(game: &Game, you: Seat, _source: ObjId, _x: i32) -> i32 {
    game.player(you).instants_sorceries_cast as i32
}
