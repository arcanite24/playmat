//! `FieldOfTheDeadCondition`: you control seven or more lands with different names.

use super::*;
use std::collections::HashSet;

pub const HANDLERS: &[Handler] = &[Handler::condition("FieldOfTheDeadCondition", check)];

fn check(game: &Game, you: Seat, _source: ObjId) -> bool {
    let mut names = HashSet::new();
    for &id in game.battlefield.iter() {
        let o = game.obj(id);
        if o.controller == you && game.has_type(id, CardType::Land) && !o.def.name.is_empty() {
            names.insert(o.def.name.as_str());
        }
    }
    names.len() >= 7
}
