//! Furious Spinesplitter: one counter for each opponent dealt damage this turn.

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::value("FuriousSpinesplitter.FuriousSpinesplitterValue", damaged_opponents)];

fn damaged_opponents(game: &Game, you: Seat, _source: ObjId, _x: i32) -> i32 {
    game.opponents_of(you)
        .iter()
        .filter(|&&opponent| game.watch.damage.iter().any(|damage| damage.to == Target::Player(opponent)))
        .count() as i32
}
