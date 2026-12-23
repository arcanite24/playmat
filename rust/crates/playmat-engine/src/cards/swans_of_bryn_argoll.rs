//! Swans of Bryn Argoll: "If a source would deal damage to Swans of Bryn Argoll, prevent that damage. The source's
//! controller draws cards equal to the damage prevented this way."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::replacement(
    "SwansOfBrynArgoll.SwansOfBrynArgollEffect",
    &[EventType::DamagePermanent],
    applies,
    replace,
)];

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

fn applies(_game: &Game, cx: &StaticCx, ev: &Event) -> bool {
    cx.preventable(ev, false) && ev.target == Some(cx.source) && ev.amount > 0
}

fn replace(game: &mut Game, cx: &StaticCx, ev: &mut Event) -> bool {
    let prevented = cx.prevent(ev, i32::MAX);
    if prevented > 0 {
        if let Some(src) = ev.source {
            let controller = source_controller(game, src);
            draw(game, controller, prevented as usize);
        }
    }
    false
}
