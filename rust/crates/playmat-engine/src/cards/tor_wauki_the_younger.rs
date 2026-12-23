//! Tor Wauki the Younger: "If another source you control would deal noncombat damage to a permanent or player, it
//! deals that much damage plus 1 to that permanent or player instead."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::replacement(
    "TorWaukiTheYounger.TorWaukiTheYoungerEffect",
    &[EventType::DamagePermanent, EventType::DamagePlayer],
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

fn applies(game: &Game, cx: &StaticCx, ev: &Event) -> bool {
    !ev.combat
        && ev.amount > 0
        && ev.source.is_some_and(|s| s != cx.source && source_controller(game, s) == cx.controller)
}

fn replace(_game: &mut Game, _cx: &StaticCx, ev: &mut Event) -> bool {
    ev.amount = ev.amount.saturating_add(1);
    false
}
