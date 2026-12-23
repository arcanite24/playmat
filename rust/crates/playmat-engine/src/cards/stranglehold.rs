//! Stranglehold: "Your opponents can't search libraries. If an opponent would begin an extra turn, that player skips
//! that turn instead."

use super::*;

pub const HANDLERS: &[Handler] =
    &[Handler::rule("Stranglehold.OpponentsCantSearchLibrariesEffect", Rule::CantSearchLibrary(opp_search))];

fn opp_search(_game: &Game, cx: &StaticCx, seat: Seat, _owner: Seat, _source: ObjId) -> bool {
    cx.opponent(seat)
}
