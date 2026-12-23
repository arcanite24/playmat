//! Spinerock Knoll: "Hideaway 4. Spinerock Knoll enters tapped. {T}: Add {R}. {R}, {T}: You may play the exiled
//! card without paying its mana cost if an opponent was dealt 7 or more damage this turn."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::condition("SpinerockKnoll.SpinerockKnollCondition", opp_dealt_seven)];

/// Whether any opponent was dealt 7 or more damage this turn.
fn opp_dealt_seven(game: &Game, you: Seat, _source: ObjId) -> bool {
    (0..game.seats()).filter(|&p| p != you).any(|opp| {
        let total: i32 = game
            .watch
            .damage
            .iter()
            .filter(|d| d.to == Target::Player(opp))
            .map(|d| d.amount)
            .sum();
        total >= 7
    })
}
