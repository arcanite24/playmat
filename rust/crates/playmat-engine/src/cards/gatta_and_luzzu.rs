//! Gatta and Luzzu: "Flash. When Gatta and Luzzu enters, choose target creature you control. If damage would be
//! dealt to that creature this turn, prevent that damage and put that many +1/+1 counters on it."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::replacement(
    "GattaAndLuzzu.GattaAndLuzzuEffect",
    &[EventType::DamagePermanent],
    applies,
    replace,
)];

/// Preventable damage to the targeted creature (while it remains the same object).
fn applies(game: &Game, cx: &StaticCx, ev: &Event) -> bool {
    cx.preventable(ev, false) && ev.target.is_some() && cx.target_obj(game, 0) == ev.target
}

/// Put that many +1/+1 counters on the creature, then prevent all of that damage.
fn replace(game: &mut Game, cx: &StaticCx, ev: &mut Event) -> bool {
    if let Some(target) = cx.target_obj(game, 0).filter(|o| game.obj(*o).zone == Zone::Battlefield) {
        if ev.amount > 0 {
            add_counters_by(game, target, "+1/+1", ev.amount, Some(cx.controller));
        }
    }
    cx.prevent(ev, i32::MAX);
    false
}
