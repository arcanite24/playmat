//! West Coast Expansion: "Draw X cards. If X is 5 or more, you may cast a Hero spell from your hand without paying
//! its mana cost."

use super::*;

pub const HANDLERS: &[Handler] =
    &[Handler::condition("WestCoastExpansion.WestCoastExpansionCondition", x_at_least_5)];

/// Checks whether the resolving spell's X is 5 or more.
fn x_at_least_5(game: &Game, _you: Seat, _source: ObjId) -> bool {
    game.resolving_item.as_ref().is_some_and(|i| i.x >= 5)
}
