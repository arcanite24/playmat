//! Kaust, Eyes of the Glade: "Whenever a creature you control that was turned face up this turn deals combat damage
//! to a player, draw a card. {T}: Turn target face-down attacking creature you control face up."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::predicate("KaustEyesOfTheGlade.KaustEyesOfTheGladePredicate", was_turned_face_up)];

fn was_turned_face_up(game: &Game, _you: Seat, _source: Option<ObjId>, id: ObjId) -> bool {
    game.obj(id).zone == Zone::Battlefield && game.watch.turned_face_up_by.iter().any(|&(o, _)| o == id)
}
