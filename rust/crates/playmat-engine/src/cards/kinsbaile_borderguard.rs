//! Kinsbaile Borderguard: "When Kinsbaile Borderguard dies, create a 1/1 white Kithkin Soldier creature token for
//! each counter on it."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::value("KinsbaileBorderguard.AllCountersCount", all_counters)];

fn all_counters(game: &Game, _you: Seat, source: ObjId, _x: i32) -> i32 {
    let o = game.obj(source);
    let counters = if o.zone == Zone::Battlefield { &o.counters } else { &o.lki_counters };
    counters.iter().map(|(_, n)| *n).sum()
}
