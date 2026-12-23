//! Sceptre of Eternal Glory: "{T}: Add one mana of any color. {T}: Add three mana of any one color. Activate only
//! if you control three or more lands with the same name."

use super::*;
use std::collections::HashMap;

pub const HANDLERS: &[Handler] =
    &[Handler::condition("SceptreOfEternalGlory.SceptreOfEternalGloryCondition", three_lands_same_name)];

fn three_lands_same_name(game: &Game, you: Seat, _source: ObjId) -> bool {
    let mut counts: HashMap<&str, usize> = HashMap::new();
    for &id in game.battlefield.iter() {
        if game.obj(id).controller == you && game.has_type(id, CardType::Land) {
            let name = game.obj(id).name();
            if !name.is_empty() {
                let c = counts.entry(name).or_insert(0);
                *c += 1;
                if *c >= 3 {
                    return true;
                }
            }
        }
    }
    false
}
