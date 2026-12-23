//! `RocketLauncherCondition`: you have controlled the source continuously since the beginning of your most recent turn.

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::condition("RocketLauncherCondition", check)];

fn check(game: &Game, _you: Seat, source: ObjId) -> bool {
    let o = game.obj(source);
    o.zone == Zone::Battlefield && !o.sick
}
