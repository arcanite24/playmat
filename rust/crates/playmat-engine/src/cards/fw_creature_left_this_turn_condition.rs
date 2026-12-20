//! `CreatureLeftThisTurnCondition`: true if a creature left the battlefield under your control this turn
//! (`CreatureLeftBattlefieldWatcher`).

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::condition("CreatureLeftThisTurnCondition", check)];

fn check(game: &Game, you: Seat, _source: ObjId) -> bool {
    game.watch.left_battlefield.iter().any(|l| l.controller == you && l.creature)
}
