//! `ImpatienceCondition`: the active player cast no spells this turn.

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::condition("ImpatienceCondition", check)];

fn check(game: &Game, _you: Seat, _source: ObjId) -> bool {
    let Some(active) = game.active else {
        return false;
    };
    !game.watch.spells.iter().any(|s| s.caster == active)
}
