//! `GrizzledWolverineCondition`: during the declare blockers step, only if at least one creature is
//! blocking the source permanent.

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::condition("GrizzledWolverineCondition", check)];

fn check(game: &Game, _you: Seat, source: ObjId) -> bool {
    if game.step != Some(Step::DeclareBlockers) {
        return false;
    }
    let o = game.obj(source);
    o.zone == Zone::Battlefield && !o.blocked_by.is_empty()
}
