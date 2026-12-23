//! `ThrastaDynamicValue`: number of spells cast by all players this turn.

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::value("ThrastaDynamicValue", calc)];

fn calc(game: &Game, _you: Seat, _source: ObjId, _x: i32) -> i32 {
    game.watch.spells.len() as i32
}
