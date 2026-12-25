//! Innkeeper's Talent: "If you would put one or more counters on a permanent or player, put twice that many of each
//! of those kinds of counters on that permanent or player instead."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::replacement(
    "InnkeepersTalent.InnkeepersTalentEffect",
    &[EventType::AddCounters],
    applies,
    replace,
)];

fn applies(_game: &Game, cx: &StaticCx, ev: &Event) -> bool {
    ev.kind == EventType::AddCounters && ev.player == cx.controller && ev.amount > 0
}

fn replace(_game: &mut Game, _cx: &StaticCx, ev: &mut Event) -> bool {
    ev.amount = ev.amount.saturating_mul(2);
    false
}
