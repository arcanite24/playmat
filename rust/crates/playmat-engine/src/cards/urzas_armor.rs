//! Urza's Armor: "If a source would deal damage to you, prevent 1 of that damage."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::replacement(
    "UrzasArmor.UrzasArmorEffect",
    &[EventType::DamagePlayer],
    applies,
    replace,
)];

fn applies(_game: &Game, cx: &StaticCx, ev: &Event) -> bool {
    cx.preventable(ev, false) && ev.player == cx.controller
}

fn replace(_game: &mut Game, cx: &StaticCx, ev: &mut Event) -> bool {
    cx.prevent(ev, 1);
    false
}
