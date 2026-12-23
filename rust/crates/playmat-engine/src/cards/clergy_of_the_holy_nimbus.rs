//! Clergy of the Holy Nimbus: "If Clergy of the Holy Nimbus would be destroyed, regenerate it."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::replacement(
    "ClergyOfTheHolyNimbus.ClergyOfTheHolyNimbusReplacementEffect",
    &[EventType::DestroyPermanent],
    applies,
    replace,
)];

fn applies(_game: &Game, cx: &StaticCx, ev: &Event) -> bool {
    ev.target == Some(cx.source)
}

fn replace(game: &mut Game, _cx: &StaticCx, ev: &mut Event) -> bool {
    let Some(id) = ev.target else {
        return false;
    };
    if ev.amount != 0 {
        return false;
    }
    let prev = game.obj(id).regen_shields;
    game.obj_mut(id).regen_shields += 1;
    let ok = regenerate(game, id);
    if !ok {
        game.obj_mut(id).regen_shields = prev;
    }
    ok
}
