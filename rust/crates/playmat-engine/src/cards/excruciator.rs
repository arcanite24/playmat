//! Excruciator: damage dealt by this creature can't be prevented.

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::replacement(
    "Excruciator.ExcruciatorEffect",
    &[EventType::DamagePlayer, EventType::DamagePermanent],
    applies,
    replace,
)];

fn applies(_: &Game, cx: &StaticCx, event: &Event) -> bool {
    event.source == Some(cx.source)
}

fn replace(_: &mut Game, _: &StaticCx, event: &mut Event) -> bool {
    event.preventable = false;
    false
}
