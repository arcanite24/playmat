//! Gavel of the Righteous: "As long as Gavel of the Righteous has four or more counters on it, equipped creature
//! has double strike."

use super::*;

pub const HANDLERS: &[Handler] =
    &[Handler::condition("GavelOfTheRighteous.GavelOfTheRighteousCondition", four_or_more_counters)];

fn four_or_more_counters(game: &Game, _you: Seat, source: ObjId) -> bool {
    let o = game.obj(source);
    o.zone == Zone::Battlefield && o.counters.iter().map(|(_, n)| *n).sum::<i32>() >= 4
}
