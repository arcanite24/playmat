//! Upwelling: "Players don't lose unspent mana as steps and phases end."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::keeps_mana("Upwelling.UpwellingRuleEffect", keeps)];

/// Prevents every player's mana pool from emptying across steps and phases.
fn keeps(_game: &Game, _cx: &StaticCx, _seat: Seat) -> [bool; 6] {
    [true; 6]
}
