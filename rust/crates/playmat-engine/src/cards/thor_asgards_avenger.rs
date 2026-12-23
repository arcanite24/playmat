//! Thor, Asgard's Avenger: "Flying. If another source you control would deal damage to an opponent or a permanent an
//! opponent controls, it deals that much damage plus 1 instead."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::replacement(
    "ThorAsgardsAvenger.ThorAsgardsAvengerEffect",
    &[EventType::DamagePlayer, EventType::DamagePermanent],
    applies,
    replace,
)];

fn applies(game: &Game, cx: &StaticCx, ev: &Event) -> bool {
    if ev.amount <= 0 {
        return false;
    }
    let Some(dmg_src) = ev.source else {
        return false;
    };
    if dmg_src == cx.source {
        return false;
    }
    if game.obj(dmg_src).controller != cx.controller {
        return false;
    }
    let target_ctrl = match ev.kind {
        EventType::DamagePlayer => ev.player,
        EventType::DamagePermanent => match ev.target {
            Some(t) => game.obj(t).controller,
            None => return false,
        },
        _ => return false,
    };
    target_ctrl != cx.controller
}

fn replace(_game: &mut Game, _cx: &StaticCx, ev: &mut Event) -> bool {
    ev.amount = ev.amount.saturating_add(1);
    false
}
