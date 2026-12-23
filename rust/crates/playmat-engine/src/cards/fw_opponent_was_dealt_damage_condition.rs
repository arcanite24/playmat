//! `OpponentWasDealtDamageCondition`: an opponent was dealt damage this turn.

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::condition("OpponentWasDealtDamageCondition", check)];

fn check(game: &Game, you: Seat, _source: ObjId) -> bool {
    game.watch.damage.iter().any(|d| d.amount > 0 && matches!(d.to, Target::Player(p) if p != you))
}
