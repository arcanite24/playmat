//! Ugin's Nexus: "If a player would begin an extra turn, that player skips that turn instead.
//! If Ugin's Nexus would be put into a graveyard from the battlefield, instead exile it and take an extra turn after
//! this one."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::replacement(
    "UginsNexus.UginsNexusExileEffect",
    &[EventType::ZoneChange],
    applies,
    replace,
)];

/// Applies when Ugin's Nexus itself would be put into a graveyard from the battlefield.
fn applies(_game: &Game, cx: &StaticCx, ev: &Event) -> bool {
    ev.target == Some(cx.source) && ev.from == Some(Zone::Battlefield) && ev.to == Some(Zone::Graveyard)
}

/// Exiles it instead and gives its controller an extra turn after this one.
fn replace(game: &mut Game, cx: &StaticCx, ev: &mut Event) -> bool {
    ev.to = Some(Zone::Exile);
    game.extra_turns.push(cx.controller);
    false
}
