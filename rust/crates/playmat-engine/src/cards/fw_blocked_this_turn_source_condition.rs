//! `BlockedThisTurnSourceCondition`: the source permanent (or its battlefield LKI) was declared
//! as a blocker this turn (Lurker).

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::condition("BlockedThisTurnSourceCondition", check)];

fn check(game: &Game, _you: Seat, source: ObjId) -> bool {
    let src = game.obj(source);
    let zcc = if src.zone == Zone::Battlefield {
        if src.phased_out {
            return false;
        }
        src.zcc
    } else if let Some(left) = game.watch.left_battlefield.iter().rev().find(|l| l.id == source) {
        left.zcc
    } else {
        return false;
    };
    game.watch.blocked.contains(&(source, zcc))
}
