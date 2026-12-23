//! Elsha of the Infinite: "You may cast noncreature spells from the top of your library. If you cast a spell this
//! way, you may cast it as though it had flash."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::predicate("CardOnTopOfLibraryPredicate.YOUR", check)];

fn check(game: &Game, you: Seat, _source: Option<ObjId>, id: ObjId) -> bool {
    game.player(you).library.last() == Some(&id)
}
