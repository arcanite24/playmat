//! `DiamondCityCondition`: two or more creatures entered the battlefield under your control this turn.

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::condition("DiamondCityCondition", check)];

fn check(game: &Game, you: Seat, _source: ObjId) -> bool {
    game.watch.entered.iter().filter(|&&(p, _, is_creature, _)| p == you && is_creature).count() >= 2
}
