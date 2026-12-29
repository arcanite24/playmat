//! First Contact: "If this spell is the first spell you've cast this game, you gain 2 life."

use super::*;

pub const HANDLERS: &[Handler] =
    &[Handler::condition("FirstContact.FirstContactCondition", is_first_spell_this_game)];

fn is_first_spell_this_game(game: &Game, you: Seat, src: ObjId) -> bool {
    if game.obj(src).zone == Zone::Stack {
        game.player(you).cast_this_game.len() == 1
    } else {
        game.player(you).cast_this_game.is_empty()
    }
}
