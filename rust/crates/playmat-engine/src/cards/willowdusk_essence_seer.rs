//! Willowdusk, Essence Seer: "{1}, {T}: Choose another target creature. Put a number of +1/+1 counters on it equal
//! to the amount of life you gained this turn or the amount of life you lost this turn, whichever is greater. Activate
//! only as a sorcery."

use super::*;

pub const HANDLERS: &[Handler] =
    &[Handler::value("WillowduskEssenceSeer.WillowduskEssenceSeerValue", max_life_gained_or_lost)];

/// Returns the greater of life gained or life lost by `you` this turn.
fn max_life_gained_or_lost(game: &Game, you: Seat, _source: ObjId, _x: i32) -> i32 {
    let p = game.player(you);
    p.life_gained.max(p.life_lost)
}
