//! You've Been Caught Stealing: "Choose one -- Threaten the Merchant: Each creature blocks this turn if able.
//! Bribe the Guards: You create a Treasure token for each opponent who was dealt damage this turn."

use super::*;

pub const HANDLERS: &[Handler] =
    &[Handler::value("YouveBeenCaughtStealing.YouveBeenCaughtStealingValue", opponents_dealt_damage)];

/// Counts opponents who were dealt damage this turn.
fn opponents_dealt_damage(game: &Game, you: Seat, _source: ObjId, _x: i32) -> i32 {
    game.opponents_of(you)
        .into_iter()
        .filter(|&opp| {
            game.watch
                .damage
                .iter()
                .any(|d| d.amount > 0 && d.to == Target::Player(opp))
        })
        .count() as i32
}
