//! Blitzball Stadium grants a trigger that draws for each kind of counter on the creature.

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::value("BlitzballStadium.BlitzballStadiumValue", counter_kinds)];

fn counter_kinds(game: &Game, _you: Seat, source: ObjId, _x: i32) -> i32 {
    let obj = game.obj(source);
    let counters = if obj.zone == Zone::Battlefield { &obj.counters } else { &obj.lki_counters };
    counters.iter().filter(|(_, n)| *n > 0).count() as i32
}
