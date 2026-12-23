//! Endless Atlas: "{2}, {T}: Draw a card. Activate only if you control three or more lands with the same name."
//! (`EndlessAtlasCondition`)

use super::*;
use std::collections::HashMap;

pub const HANDLERS: &[Handler] = &[Handler::condition(
    "EndlessAtlas.EndlessAtlasCondition",
    three_same_name_lands,
)];

fn three_same_name_lands(game: &Game, you: Seat, _source: ObjId) -> bool {
    let mut counts: HashMap<&str, usize> = HashMap::new();
    for &id in game.battlefield.iter() {
        let o = game.obj(id);
        if o.controller == you && game.has_type(id, CardType::Land) {
            let n = counts.entry(o.name()).or_insert(0);
            *n += 1;
            if *n >= 3 {
                return true;
            }
        }
    }
    false
}
