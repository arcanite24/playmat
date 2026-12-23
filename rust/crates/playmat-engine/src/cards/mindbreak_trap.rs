//! Mindbreak Trap: "If an opponent cast three or more spells this turn, you may pay {0} rather than pay Mindbreak
//! Trap's mana cost. Exile any number of target spells."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::condition("MindbreakTrap.MindbreakTrapCondition", three_spells)];

fn three_spells(game: &Game, you: Seat, _source: ObjId) -> bool {
    game.opponents_of(you).into_iter().any(|opp| game.player(opp).spells_cast >= 3)
}
