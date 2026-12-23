//! Mad Dog: "At the beginning of your end step, if Mad Dog didn't attack or come under your control this turn,
//! sacrifice it."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::condition("MadDog.MadDogCondition", check)];

fn check(game: &Game, _you: Seat, source: ObjId) -> bool {
    let o = game.obj(source);
    o.zone == Zone::Battlefield && !o.sick && !game.attacked_this_turn.contains(&(source, o.zcc))
}
