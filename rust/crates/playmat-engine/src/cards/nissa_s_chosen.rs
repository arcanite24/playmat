//! Nissa's Chosen: "If Nissa's Chosen would die, put it on the bottom of its owner's library instead."

use super::*;

pub const HANDLERS: &[Handler] =
    &[Handler::replacement("NissasChosen.NissasChosenEffect", &[EventType::ZoneChange], applies, replace)];

/// True when Nissa's Chosen itself would move from the battlefield to a graveyard.
fn applies(_game: &Game, cx: &StaticCx, ev: &Event) -> bool {
    ev.target == Some(cx.source) && ev.from == Some(Zone::Battlefield) && ev.to == Some(Zone::Graveyard)
}

/// Replaces the destination with the library; `move_to` pushes the card onto the bottom of its owner's library.
fn replace(_game: &mut Game, _cx: &StaticCx, ev: &mut Event) -> bool {
    ev.to = Some(Zone::Library);
    false
}
