//! Antagonism: "At the beginning of each player's end step, Antagonism deals 2 damage to that player unless one of
//! their opponents was dealt damage this turn."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::condition("Antagonism.AntagonismCondition", cond)];

/// True when none of the active player's opponents were dealt damage this turn.
fn cond(game: &Game, _you: Seat, _src: ObjId) -> bool {
    let Some(active) = game.active else { return false };
    !game.watch.damage.iter().any(|d| {
        d.amount > 0 && matches!(d.to, Target::Player(p) if p != active && !game.player(p).lost)
    })
}
