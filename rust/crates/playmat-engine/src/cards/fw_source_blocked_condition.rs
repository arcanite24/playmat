//! `SourceBlockedCondition`: true when the source permanent is on the battlefield and blocked this combat.

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::condition("SourceBlockedCondition", source_blocked)];

fn source_blocked(game: &Game, _you: Seat, source: ObjId) -> bool {
    let o = game.obj(source);
    o.zone == Zone::Battlefield && !o.phased_out && o.attacking.is_some() && o.blocked
}
