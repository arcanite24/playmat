//! `GrimServantPredicate`: card has mana value less than or equal to your devotion to black.

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::predicate("GrimServantPredicate", pred)];

fn pred(game: &Game, you: Seat, source: Option<ObjId>, id: ObjId) -> bool {
    let src = source.unwrap_or(ObjId(0));
    let devotion_b =
        game.value(&Amount::Of(crate::card::Value::Devotion { c: Color::B, c2: None }), you, src, 0);
    (game.obj(id).def.mana_value() as i32) <= devotion_b
}
