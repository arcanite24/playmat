//! Abstruse Archaic: "Vigilance. {1}, {T}: Copy target activated or triggered ability you control from a colorless
//! source. You may choose new targets for the copy."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::predicate("AbstruseArchaic.AbstruseArchaicPredicate", pred)];

fn pred(game: &Game, _you: Seat, _src: Option<ObjId>, id: ObjId) -> bool {
    game.stack.iter().any(|item| {
        item.card == id && (item.ability.is_some() || item.delayed.is_some()) && game.colors(item.card).is_empty()
    })
}
