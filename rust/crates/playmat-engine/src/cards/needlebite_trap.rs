//! Needlebite Trap: "If an opponent gained life this turn, you may pay {B} rather than pay Needlebite Trap's mana
//! cost."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::condition(
    "NeedlebiteTrap.NeedlebiteTrapCondition",
    opponent_gained_life,
)];

fn opponent_gained_life(game: &Game, you: Seat, _source: ObjId) -> bool {
    game.opponents_of(you)
        .into_iter()
        .any(|opp| game.player(opp).life_gained > 0)
}
