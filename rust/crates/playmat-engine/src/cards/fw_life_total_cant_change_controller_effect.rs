//! `LifeTotalCantChangeControllerEffect(duration)`: "Your life total can't change."
//! (Platinum Emperion, Flare of Fortitude, Perch Protection, Teferi's Protection)

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::replacement(
    "LifeTotalCantChangeControllerEffect",
    &[EventType::GainLife, EventType::LoseLife],
    applies,
    replace,
)
.args(&["one_of:Duration.WhileOnBattlefield|Duration.EndOfTurn|Duration.UntilYourNextTurn"])];

fn applies(_: &Game, cx: &StaticCx, ev: &Event) -> bool {
    ev.player == cx.controller && ev.amount != 0
}

fn replace(_: &mut Game, _: &StaticCx, _: &mut Event) -> bool {
    true
}
