//! Thought Sponge: "Flash. Thought Sponge enters with a number of +1/+1 counters on it equal to the greatest number
//! of cards an opponent has drawn this turn. When Thought Sponge dies, draw cards equal to its power."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::value("ThoughtSponge.ThoughtSpongeValue", max_opp_drawn)];

fn max_opp_drawn(game: &Game, you: Seat, _source: ObjId, _x: i32) -> i32 {
    game.opponents_of(you)
        .into_iter()
        .map(|p| game.player(p).drawn as i32)
        .max()
        .unwrap_or(0)
}
