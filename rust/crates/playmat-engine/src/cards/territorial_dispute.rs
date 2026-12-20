//! Territorial Dispute: "At the beginning of your upkeep, sacrifice Territorial Dispute unless you sacrifice a land.
//! Players can't play lands."

use super::*;

pub const HANDLERS: &[Handler] =
    &[Handler::rule("TerritorialDispute.TerritorialDisputeEffect", Rule::CantPlayLands(all_players))];

/// `PLAY_LAND` by any player while Territorial Dispute is on the battlefield.
fn all_players(game: &Game, cx: &StaticCx, _seat: Seat) -> bool {
    game.obj(cx.source).zone == Zone::Battlefield
}
