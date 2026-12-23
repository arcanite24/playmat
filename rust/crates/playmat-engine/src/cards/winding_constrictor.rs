//! Winding Constrictor: "If one or more counters would be put on an artifact or creature you control, that many
//! plus one of each of those kinds of counters are put on that permanent instead. If you would get one or more
//! counters, you get that many plus one of each of those kinds of counters instead."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::replacement(
    "WindingConstrictor.WindingConstrictorPlayerEffect",
    &[EventType::AddCounters],
    applies,
    replace,
)];

/// Matches one or more counters being added to the controller (`ev.target` is `None`).
fn applies(_game: &Game, cx: &StaticCx, ev: &Event) -> bool {
    ev.kind == EventType::AddCounters && ev.target.is_none() && ev.player == cx.controller && ev.amount > 0
}

/// Adds one extra counter of that kind.
fn replace(_game: &mut Game, _cx: &StaticCx, ev: &mut Event) -> bool {
    ev.amount = ev.amount.saturating_add(1);
    false
}
