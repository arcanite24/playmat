//! Lymph Sliver: "All Sliver creatures have absorb 1. (If a source would deal damage to a Sliver, prevent 1 of
//! that damage.)"

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::replacement(
    "LymphSliver.SliverAbsorbEffect",
    &[EventType::DamagePermanent],
    applies,
    replace,
)];

/// Preventable damage that would be dealt to the permanent granted absorb 1
fn applies(_game: &Game, cx: &StaticCx, ev: &Event) -> bool {
    ev.kind == EventType::DamagePermanent && ev.target == Some(cx.source) && cx.preventable(ev, false)
}

/// Prevents 1 of that damage (not consumable)
fn replace(_game: &mut Game, cx: &StaticCx, ev: &mut Event) -> bool {
    cx.prevent(ev, 1);
    false
}
