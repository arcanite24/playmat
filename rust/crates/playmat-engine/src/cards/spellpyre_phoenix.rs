//! Spellpyre Phoenix: "At the beginning of each end step, if you cycled two or more cards this turn, return
//! Spellpyre Phoenix from your graveyard to your hand."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::condition("SpellpyrePhoenix.SpellpyrePhoenixCondition", cycled_two_plus)];

fn cycled_two_plus(game: &Game, you: Seat, _src: ObjId) -> bool {
    game.watch.cycled.iter().filter(|(s, _)| *s == you).count() >= 2
}
