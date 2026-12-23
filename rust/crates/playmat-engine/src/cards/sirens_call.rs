//! `BeforeAttackersAreDeclaredCondition`: true before the declare attackers step has started this turn.

use super::*;

pub const HANDLERS: &[Handler] =
    &[Handler::condition("BeforeAttackersAreDeclaredCondition", check)];

fn check(game: &Game, _you: Seat, _source: ObjId) -> bool {
    game.step.is_some_and(|s| s < Step::DeclareAttackers)
}
