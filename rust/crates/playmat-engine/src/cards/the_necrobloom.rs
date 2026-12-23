//! The Necrobloom: "Landfall -- Whenever a land you control enters, create a 0/1 green Plant creature token. If
//! you control seven or more lands with different names, create a 2/2 black Zombie creature token instead."

use super::*;
use std::collections::HashSet;

pub const HANDLERS: &[Handler] = &[Handler::condition("TheNecrobloom.TheNecrobloomCondition", seven_diff_lands)];

fn seven_diff_lands(game: &Game, you: Seat, _source: ObjId) -> bool {
    let mut names: HashSet<&str> = HashSet::new();
    for &o in game.battlefield.iter() {
        let obj = game.obj(o);
        if obj.controller == you && game.has_type(o, CardType::Land) {
            let n = obj.name();
            if !n.is_empty() {
                names.insert(n);
            }
        }
    }
    names.len() >= 7
}
