//! Windbrisk Heights: "{W}, {T}: You may play the exiled card without paying its mana cost if you attacked with three or
//! more creatures this turn."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::condition("WindbriskHeights.WindbriskHeightsAttackersCondition", holds)];

fn holds(game: &Game, you: Seat, _source: ObjId) -> bool {
    game.player(you).attackers_this_turn >= 3
}
