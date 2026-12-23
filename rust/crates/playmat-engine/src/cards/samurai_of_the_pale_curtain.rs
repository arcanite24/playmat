//! Samurai of the Pale Curtain: "If a permanent would be put into a graveyard, exile it instead."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::replacement(
    "SamuraiOfThePaleCurtain.SamuraiOfThePaleCurtainEffect",
    &[EventType::ZoneChange],
    applies,
    replace,
)];

/// Applies when a permanent leaves the battlefield heading to a graveyard.
fn applies(_game: &Game, _cx: &StaticCx, ev: &Event) -> bool {
    ev.from == Some(Zone::Battlefield) && ev.to == Some(Zone::Graveyard)
}

/// Exiles the permanent instead of putting it into a graveyard.
fn replace(_game: &mut Game, _cx: &StaticCx, ev: &mut Event) -> bool {
    ev.to = Some(Zone::Exile);
    false
}
