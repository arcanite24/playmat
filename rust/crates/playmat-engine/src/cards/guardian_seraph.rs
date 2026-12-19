//! Guardian Seraph: "Flying. If a source an opponent controls would deal damage to you, prevent 1 of that damage."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::replacement(
    "GuardianSeraph.GuardianSeraphEffect",
    &[EventType::DamagePlayer],
    applies,
    replace,
)];

/// `game.getControllerId` / owner fallback for a damage source object
fn source_controller(game: &Game, id: ObjId) -> Seat {
    if let Some(item) = game.stack.iter().find(|i| i.card == id && i.ability.is_none()) {
        return item.controller;
    }
    let o = game.obj(id);
    if o.zone == Zone::Battlefield || o.zone == Zone::Stack || game.lookback.contains(&id) {
        o.controller
    } else {
        o.owner
    }
}

/// Preventable damage to you from a source an opponent controls
fn applies(game: &Game, cx: &StaticCx, ev: &Event) -> bool {
    ev.kind == EventType::DamagePlayer
        && ev.player == cx.controller
        && cx.preventable(ev, false)
        && ev.source.is_some_and(|src| cx.opponent(source_controller(game, src)))
}

/// Prevents 1 of that damage (not consumable)
fn replace(_game: &mut Game, cx: &StaticCx, ev: &mut Event) -> bool {
    cx.prevent(ev, 1);
    false
}
