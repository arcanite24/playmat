//! Proper Burial: "Whenever a creature you control dies, you gain life equal to that creature's toughness."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::value("ProperBurial.ProperBurialValue", died_toughness)];

fn died_toughness(game: &Game, _you: Seat, _source: ObjId, _x: i32) -> i32 {
    let Some((died, _)) = game.resolving_item.as_ref().and_then(|i| i.died) else {
        return 0;
    };
    game.obj(died).toughness_lki.unwrap_or(0)
}
