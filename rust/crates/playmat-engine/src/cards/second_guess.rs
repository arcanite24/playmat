//! Second Guess: "Counter target spell that's the second spell cast this turn."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::predicate("SecondGuess.SecondSpellPredicate", is_second_spell)];

/// Matches the second spell cast this turn.
fn is_second_spell(game: &Game, _you: Seat, _source: Option<ObjId>, id: ObjId) -> bool {
    game.watch.spells.get(1).is_some_and(|s| s.card == id)
}
