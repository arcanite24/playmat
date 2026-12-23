//! `LictorCondition`: a creature entered the battlefield under an opponent's control this turn.

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::condition("LictorCondition", check)];

fn check(game: &Game, you: Seat, _source: ObjId) -> bool {
    game.watch.entered.iter().any(|&(p, _, is_creature, _)| p != you && is_creature)
}
