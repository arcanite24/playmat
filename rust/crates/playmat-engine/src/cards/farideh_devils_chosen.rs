//! Farideh, Devil's Chosen: "Dark One's Own Luck - Whenever you roll one or more dice, Farideh, Devil's Chosen gains
//! flying and menace until end of turn. If any of those results was 10 or higher, draw a card."

use super::*;

pub const HANDLERS: &[Handler] =
    &[Handler::condition("FaridehDevilsChosen.FaridehDevilsChosenCondition", max_roll_at_least_10)];

/// Checks whether the highest die result recorded on the resolving trigger (`t.x = best` in `roll_die`) is at least 10.
fn max_roll_at_least_10(game: &Game, you: Seat, src: ObjId) -> bool {
    game.resolving_item.as_ref().is_some_and(|item| item.card == src && item.controller == you && item.x >= 10)
}
