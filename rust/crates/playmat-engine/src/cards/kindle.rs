//! Kindle: "Kindle deals X damage to any target, where X is 2 plus the number of cards named Kindle in all
//! graveyards."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::value("Kindle.KindleCardsInAllGraveyardsCount", count)];

fn count(game: &Game, _you: Seat, _source: ObjId, _x: i32) -> i32 {
    let in_yards: i32 = (0..game.seats())
        .flat_map(|s| game.player(s).graveyard.iter())
        .filter(|&&c| game.obj(c).name() == "Kindle")
        .count() as i32;
    2 + in_yards
}
