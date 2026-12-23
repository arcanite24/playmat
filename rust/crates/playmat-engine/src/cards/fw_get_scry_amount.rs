//! `GetScryAmount`: the number of cards looked at while scrying for a `ScryTriggeredAbility`.
//! `rules::scried` stores that amount on the triggered `StackItem::x`.

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::value("GetScryAmount", get_scry_amount)];

fn get_scry_amount(_game: &Game, _you: Seat, _source: ObjId, x: i32) -> i32 {
    x
}
