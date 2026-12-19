//! Energy Field: "Prevent all damage that would be dealt to you by sources you don't control."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::replacement(
    "EnergyField.EnergyFieldEffect",
    &[EventType::DamagePlayer],
    applies,
    replace,
)];

/// Preventable damage to you from any source you do not control.
fn applies(game: &Game, cx: &StaticCx, ev: &Event) -> bool {
    ev.kind == EventType::DamagePlayer
        && ev.player == cx.controller
        && cx.preventable(ev, false)
        && ev.source.is_none_or(|s| source_controller(game, s) != cx.controller)
}

/// `game.getControllerId(id)`: a spell's controller on the stack, else the object's controller.
fn source_controller(game: &Game, id: ObjId) -> Seat {
    game.resolving_item
        .as_ref()
        .filter(|i| i.card == id && i.ability.is_none() && i.delayed.is_none())
        .or_else(|| game.stack.iter().rev().find(|i| i.card == id && i.ability.is_none() && i.delayed.is_none()))
        .map_or(game.obj(id).controller, |i| i.controller)
}

/// Prevent all of that damage.
fn replace(_game: &mut Game, cx: &StaticCx, ev: &mut Event) -> bool {
    cx.prevent(ev, i32::MAX);
    false
}
