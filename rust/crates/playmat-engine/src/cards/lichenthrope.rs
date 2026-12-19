//! Lichenthrope: "If damage would be dealt to Lichenthrope, put that many -1/-1 counters on it instead. At the
//! beginning of your upkeep, remove a -1/-1 counter from Lichenthrope."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::replacement(
    "Lichenthrope.LichenthropeEffect",
    &[EventType::DamagePermanent],
    applies,
    replace,
)];

/// Any damage event targeting Lichenthrope (replacement, not prevention).
fn applies(_game: &Game, cx: &StaticCx, ev: &Event) -> bool {
    ev.target == Some(cx.source)
}

/// Put that many -1/-1 counters on Lichenthrope and replace the damage.
fn replace(game: &mut Game, cx: &StaticCx, ev: &mut Event) -> bool {
    if ev.amount > 0 && game.obj(cx.source).zone == Zone::Battlefield {
        add_counters_by(game, cx.source, "-1/-1", ev.amount, Some(cx.controller));
    }
    true
}
