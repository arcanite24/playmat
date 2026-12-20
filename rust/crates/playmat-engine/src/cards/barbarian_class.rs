//! Barbarian Class: "If you would roll one or more dice, instead roll that many dice plus one and ignore the lowest
//! roll."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::replacement(
    "BarbarianClass.BarbarianClassEffect",
    &[EventType::RollDice],
    applies,
    replace,
)];

/// Applies whenever the controller would roll one or more numerical dice (`rules::roll_die` only rolls numerical dice).
fn applies(_game: &Game, cx: &StaticCx, ev: &Event) -> bool {
    ev.player == cx.controller
}

/// Adds one extra die to the roll (`rules::roll_die` keeps the highest result, ignoring the lower roll).
fn replace(_game: &mut Game, _cx: &StaticCx, ev: &mut Event) -> bool {
    ev.amount = ev.amount.saturating_add(1);
    false
}
