//! Emerald Dragon // Dissonant Wave: "Flying, trample. Dissonant Wave: Counter target activated or triggered
//! ability from a noncreature source."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::predicate("EmeraldDragon.EmeraldDragonPredicate", noncreature_source)];

fn noncreature_source(game: &Game, _you: Seat, _source: Option<ObjId>, id: ObjId) -> bool {
    !game.has_type(id, CardType::Creature)
}
