//! Shadow of Doubt: "Players can't search libraries this turn. Draw a card."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::rule(
    "ShadowOfDoubt.LibrariesCantBeSearchedEffect",
    Rule::CantSearchLibrary(always),
)];

fn always(_game: &Game, _cx: &StaticCx, _seat: Seat, _owner: Seat, _source: ObjId) -> bool {
    true
}
