//! Twinning Glass: "{1}, {T}: You may cast a spell from your hand without paying its mana cost if it has the same
//! name as a spell that was cast this turn."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::predicate("TwinningGlass.TwinningGlassPredicate", check)];

fn check(game: &Game, _you: Seat, _source: Option<ObjId>, id: ObjId) -> bool {
    let name = game.obj(id).name();
    game.watch.spells.iter().any(|s| game.obj(s.card).name() == name)
}
