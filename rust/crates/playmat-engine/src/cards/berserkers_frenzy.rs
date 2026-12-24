//! Berserker's Frenzy can be cast before blockers are declared.

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::condition("BerserkersFrenzyCondition", before_blockers)];

fn before_blockers(game: &Game, _you: Seat, _source: ObjId) -> bool {
    game.step.is_none_or(|step| step < crate::state::Step::DeclareBlockers)
}
