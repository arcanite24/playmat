//! Welcome the Dead: "Draw two cards, then discard a card and you lose 2 life. Create X tapped 2/2 black Zombie
//! Druid creature tokens, where X is the number of cards that were put into your graveyard from your hand or library
//! this turn. Flashback {5}{B}."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::value("WelcomeTheDead.WelcomeTheDeadValue", from_hand_or_library)];

/// Counts cards put into your graveyard from your hand or library this turn.
fn from_hand_or_library(game: &Game, you: Seat, _source: ObjId, _x: i32) -> i32 {
    let from_hand = game.watch.discarded.iter().filter(|&&s| s == you).count();
    let from_library = game.watch.library_to_graveyard.iter().filter(|&&s| s == you).count();
    (from_hand + from_library) as i32
}
