//! Mwonvuli Ooze: "Cumulative upkeep {2}. Mwonvuli Ooze's power and toughness are each equal to 1 plus twice the
//! number of age counters on it."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::value("MwonvuliOoze.MwonvuliOozePTValue", value)];

fn value(game: &Game, _you: Seat, source: ObjId, _x: i32) -> i32 {
    2 * game.obj(source).counter("age") + 1
}
