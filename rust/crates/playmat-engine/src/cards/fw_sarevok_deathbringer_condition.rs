//! `SarevokDeathbringerCondition`: a permanent left the battlefield this turn (RevoltWatcher.checkAny).

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::condition("SarevokDeathbringerCondition", check)];

fn check(game: &Game, _you: Seat, _source: ObjId) -> bool {
    !game.watch.left_battlefield.is_empty()
}
