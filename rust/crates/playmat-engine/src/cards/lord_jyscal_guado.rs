//! Lord Jyscal Guado: "At the beginning of each end step, if you put a counter on a creature this turn, investigate."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::condition(
    "LordJyscalGuado.LordJyscalGuadoCondition",
    put_counter_on_creature,
)];

fn put_counter_on_creature(game: &Game, you: Seat, _source: ObjId) -> bool {
    game.watch
        .counters_put
        .iter()
        .any(|(by, _, _, _, _, is_creature)| *by == Some(you) && *is_creature)
}
