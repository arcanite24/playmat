//! Solfatara: "Target player can't play lands this turn. Draw a card at the beginning of the next turn's upkeep."

use super::*;

pub const HANDLERS: &[Handler] =
    &[Handler::rule("Solfatara.SolfataraEffect", Rule::CantPlayLands(targeted_player))];

/// `PLAY_LAND` by the player targeted when Solfatara resolved.
fn targeted_player(_game: &Game, cx: &StaticCx, seat: Seat) -> bool {
    cx.target_player(0) == Some(seat)
}
