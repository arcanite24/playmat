//! Wyll, Blade of Frontiers: "If you would roll one or more dice, instead roll that many dice plus one and ignore
//! the lowest roll. Whenever you roll one or more dice, put a +1/+1 counter on Wyll, Blade of Frontiers."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::replacement(
    "WyllBladeOfFrontiers.WyllBladeOfFrontiersEffect",
    &[EventType::RollDice],
    applies,
    replace,
)];

fn applies(_game: &Game, cx: &StaticCx, ev: &Event) -> bool {
    ev.player == cx.controller
}

fn replace(_game: &mut Game, _cx: &StaticCx, ev: &mut Event) -> bool {
    ev.amount = ev.amount.saturating_add(1);
    false
}
