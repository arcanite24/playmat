//! Twenty-Toed Toad: "Whenever Twenty-Toed Toad attacks, you win the game if there are twenty or more counters on it
//! or you have twenty or more cards in hand."

use super::*;

pub const HANDLERS: &[Handler] =
    &[Handler::condition("TwentyToedToad.TwentyToedToadCondition", twenty_hand_or_counters)];

fn twenty_hand_or_counters(game: &Game, you: Seat, source: ObjId) -> bool {
    if game.player(you).hand.len() >= 20 {
        return true;
    }
    let o = game.obj(source);
    o.zone == Zone::Battlefield && o.counters.iter().map(|(_, n)| *n).sum::<i32>() >= 20
}
