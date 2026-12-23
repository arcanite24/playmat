//! Bellowing Elk: "As long as you had another creature enter the battlefield under your control this turn, Bellowing
//! Elk has trample and indestructible."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::condition("BellowingElk.BellowingElkCondition", check)];

/// True if another creature (different object id from this Elk) entered under `you`'s control this turn.
fn check(game: &Game, you: Seat, source: ObjId) -> bool {
    game.watch
        .entered
        .iter()
        .zip(game.watch.entered_permanents.iter())
        .any(|(&(_, _, is_creature, _), &(id, _, ctrl))| is_creature && ctrl == you && id != source)
}
