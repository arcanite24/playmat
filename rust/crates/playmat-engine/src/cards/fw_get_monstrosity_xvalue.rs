//! `GetMonstrosityXValue`: the monstrosity X value of a `BecomesMonstrousSourceTriggeredAbility`
//! (Bantha Herd, Vitality Hunter). `BecomeMonstrousSourceEffect` sets `StackItem.x` to that value.

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::value("GetMonstrosityXValue", calc)];

fn calc(_game: &Game, _you: Seat, _source: ObjId, x: i32) -> i32 {
    x
}
