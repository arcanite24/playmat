//! Frodo, Adventurous Hobbit: "Partner with Sam, Loyal Attendant. Vigilance. Whenever Frodo, Adventurous Hobbit
//! attacks, if you gained 3 or more life this turn, the Ring tempts you. Then if Frodo is your Ring-bearer and the
//! Ring has tempted you two or more times this game, draw a card."

use super::*;

pub const HANDLERS: &[Handler] =
    &[Handler::condition("FrodoAdventurousHobbit.FrodoAdventurousHobbitCondition", cond)];

fn cond(game: &Game, you: Seat, src: ObjId) -> bool {
    let o = game.obj(src);
    o.zone == Zone::Battlefield && o.ring_bearer && game.player(you).tempted_count >= 2
}
