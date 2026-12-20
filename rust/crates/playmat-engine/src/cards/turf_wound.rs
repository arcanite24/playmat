//! Turf Wound: "Target player can't play land cards this turn. Draw a card."

use super::*;

pub const HANDLERS: &[Handler] =
    &[Handler::rule("TurfWound.TurfWoundEffect", Rule::CantPlayLands(target_player))];

/// `PLAY_LAND` by the targeted player
fn target_player(_: &Game, cx: &StaticCx, seat: Seat) -> bool {
    cx.target_player(0) == Some(seat)
}
