//! Innocuous Researcher:
//! - "Parley: Whenever Innocuous Researcher attacks, each player reveals the top card of their library. For each
//!   nonland card revealed this way, you investigate. Then each player draws a card."
//! - "At the beginning of your end step, you may untap all lands you control. If you do, you can't cast spells until
//!   your next turn."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::rule(
    "InnocuousResearcher.InnocuousResearcherEffect",
    Rule::CantCast(controller_cant_cast),
)
.until_your_next_turn()];

fn controller_cant_cast(_game: &Game, cx: &StaticCx, seat: Seat, _id: ObjId, _face: &CardDef) -> bool {
    seat == cx.controller
}
