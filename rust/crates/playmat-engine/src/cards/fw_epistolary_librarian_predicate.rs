//! `EpistolaryLibrarianPredicate`: card has mana value less than or equal to the number of attacking creatures.

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::predicate("EpistolaryLibrarianPredicate", pred)];

fn pred(game: &Game, _you: Seat, _source: Option<ObjId>, id: ObjId) -> bool {
    let attacking = game
        .battlefield
        .iter()
        .filter(|&&oid| {
            let o = game.obj(oid);
            game.has_type(oid, CardType::Creature)
                && (o.attacking.is_some() || o.attacking_pw.is_some())
        })
        .count() as i32;
    (game.obj(id).def.mana_value() as i32) <= attacking
}
