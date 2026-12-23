//! Stella Lee, Wild Card: "Whenever you cast your second spell each turn, exile the top card of your library. Until
//! the end of your next turn, you may play that card. {T}: Copy target instant or sorcery spell you control. You may
//! choose new targets for the copy. Activate only if you've cast three or more spells this turn."

use super::*;

pub const HANDLERS: &[Handler] =
    &[Handler::condition("StellaLeeWildCard.StellaLeeWildCardCondition", cast_three_or_more)];

fn cast_three_or_more(game: &Game, you: Seat, _src: ObjId) -> bool {
    game.player(you).spells_cast >= 3
}
