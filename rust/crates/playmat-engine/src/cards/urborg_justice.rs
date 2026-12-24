//! Urborg Justice: "Target opponent sacrifices a creature for each creature put into your graveyard from the
//! battlefield this turn."

use super::*;

pub const HANDLERS: &[Handler] =
    &[Handler::value("UrborgJustice.UrborgJusticeDynamicValue", creatures_died_owned_by_you)];

/// Counts creature permanents put into your graveyard from the battlefield this turn.
fn creatures_died_owned_by_you(game: &Game, you: Seat, _source: ObjId, _x: i32) -> i32 {
    game.watch
        .left_battlefield
        .iter()
        .filter(|l| l.died && l.creature && l.owner == you)
        .count() as i32
}
