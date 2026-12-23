//! Emrakul, the World Anew: "When you cast this spell, gain control of all creatures target player controls. Flying,
//! protection from spells and from permanents that were cast this turn. When Emrakul leaves the battlefield,
//! sacrifice all creatures you control. Madness -- Pay six {C}."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::predicate("EmrakulTheWorldAnew.EmrakulTheWorldAnewPredicate", pred)];

fn pred(game: &Game, _you: Seat, _src: Option<ObjId>, id: ObjId) -> bool {
    let o = game.obj(id);
    if o.zone != Zone::Battlefield || o.cast_from.is_none() {
        return false;
    }
    game.watch.spells.iter().any(|s| s.card == id)
}
