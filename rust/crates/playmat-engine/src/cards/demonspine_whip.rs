//! Demonspine Whip: "{X}: Equipped creature gets +X/+0 until end of turn."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::value("DemonspineWhip.XPaid", x_paid)];

fn x_paid(_game: &Game, _you: Seat, _source: ObjId, x: i32) -> i32 {
    x
}
