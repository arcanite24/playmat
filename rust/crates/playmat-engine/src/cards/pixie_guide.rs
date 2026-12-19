//! Pixie Guide: "Flying. Grant an Advantage: If you would roll one or more dice, instead roll that many dice plus
//! one and ignore the lowest roll."

use super::*;

pub const HANDLERS: &[Handler] =
    &[Handler::replacement("PixieGuide.PixieGuideEffect", &[EventType::RollDice], applies, replace)];

/// Applies when the controller would roll one or more numerical dice.
fn applies(_: &Game, cx: &StaticCx, ev: &Event) -> bool {
    ev.kind == EventType::RollDice && ev.player == cx.controller
}

/// Rolls one extra die (`rules::roll_die` keeps the highest roll, ignoring the lowest).
fn replace(_: &mut Game, _: &StaticCx, ev: &mut Event) -> bool {
    ev.amount += 1;
    false
}
