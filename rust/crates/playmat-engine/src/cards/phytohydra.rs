//! Phytohydra: "If damage would be dealt to Phytohydra, put that many +1/+1 counters on it instead."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::replacement(
    "Phytohydra.PhytohydraEffect",
    &[EventType::DamagePermanent],
    applies,
    replace,
)];

/// Any damage that would be dealt to Phytohydra.
fn applies(_game: &Game, cx: &StaticCx, ev: &Event) -> bool {
    ev.target == Some(cx.source)
}

/// Replaces the damage with that many +1/+1 counters on Phytohydra.
fn replace(game: &mut Game, cx: &StaticCx, ev: &mut Event) -> bool {
    if ev.amount > 0 && game.obj(cx.source).zone == Zone::Battlefield {
        add_counters_by(game, cx.source, "+1/+1", ev.amount, Some(cx.controller));
    }
    true
}
