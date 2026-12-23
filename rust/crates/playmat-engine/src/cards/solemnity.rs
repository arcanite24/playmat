//! Solemnity: "Players can't get counters. Counters can't be put on artifacts, creatures, enchantments, or lands."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::replacement(
    "Solemnity.SolemnityEffect",
    &[EventType::AddCounters],
    applies,
    replace,
)];

/// Matches counters added to a player (`ev.target` is `None`).
fn applies(_game: &Game, _cx: &StaticCx, ev: &Event) -> bool {
    ev.kind == EventType::AddCounters && ev.target.is_none()
}

/// Replaces adding counters to a player with nothing.
fn replace(_game: &mut Game, _cx: &StaticCx, _ev: &mut Event) -> bool {
    true
}
