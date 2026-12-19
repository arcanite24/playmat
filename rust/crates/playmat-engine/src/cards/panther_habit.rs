//! Panther Habit: "If equipped creature would be dealt damage, prevent that damage and put that many +1/+1 counters
//! on it. Equip {2}."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::replacement(
    "PantherHabit.PantherHabitEffect",
    &[EventType::DamagePermanent],
    applies,
    replace,
)];

/// Matches damage to the equipped creature even when damage cannot be prevented (counters are still placed).
fn applies(game: &Game, cx: &StaticCx, ev: &Event) -> bool {
    game.obj(cx.source).zone == Zone::Battlefield
        && ev.target.is_some()
        && ev.target == game.attached(cx.source)
}

fn replace(game: &mut Game, cx: &StaticCx, ev: &mut Event) -> bool {
    if let Some(equipped) = game.attached(cx.source).filter(|&id| game.obj(id).zone == Zone::Battlefield) {
        if ev.amount > 0 {
            add_counters_by(game, equipped, "+1/+1", ev.amount, Some(cx.controller));
        }
    }
    cx.prevent(ev, i32::MAX);
    false
}
