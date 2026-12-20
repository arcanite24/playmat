//! Grid Monitor: "You can't cast creature spells."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::rule("GridMonitor.GridMonitorEffect", Rule::CantCast(cant_cast))];

/// You can't cast creature spells
fn cant_cast(_game: &Game, cx: &StaticCx, seat: Seat, _id: ObjId, face: &CardDef) -> bool {
    seat == cx.controller && face.is(CardType::Creature)
}
