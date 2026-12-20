//! `AttachedAttackingCondition`: true while the source permanent is on the battlefield and attached to an
//! attacking permanent.

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::condition("AttachedAttackingCondition", check)];

fn check(game: &Game, _you: Seat, source: ObjId) -> bool {
    game.obj(source).zone == Zone::Battlefield
        && game.attached(source).is_some_and(|perm| game.obj(perm).attacking.is_some())
}
