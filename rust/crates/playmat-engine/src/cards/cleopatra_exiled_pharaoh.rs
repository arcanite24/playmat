//! Cleopatra, Exiled Pharaoh's value is the number of counters on the creature that died for its trigger.

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::value("CleopatraExiledPharaoh.CountersDiedCreatureCount", died_counters)];

fn died_counters(game: &Game, _you: Seat, _source: ObjId, _x: i32) -> i32 {
    let Some((died, _)) = game.resolving_item.as_ref().and_then(|item| item.died) else { return 0 };
    game.obj(died).lki_counters.iter().map(|(_, amount)| *amount).sum()
}
