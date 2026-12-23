//! `SpellstutterSpritePredicate`: mana value less than or equal to the number of Faeries you control.

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::predicate("SpellstutterSpritePredicate", pred)];

fn pred(game: &Game, you: Seat, _source: Option<ObjId>, id: ObjId) -> bool {
    let faeries = game
        .battlefield
        .iter()
        .filter(|&&oid| game.obj(oid).controller == you && game.has_subtype(oid, "Faerie"))
        .count() as i32;
    (game.obj(id).def.mana_value() as i32) <= faeries
}
