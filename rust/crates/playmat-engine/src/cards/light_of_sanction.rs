//! Light of Sanction: "Prevent all damage that would be dealt to creatures you control by sources you control."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::replacement(
    "LightOfSanction.LightOfSanctionEffect",
    &[EventType::DamagePermanent],
    applies,
    replace,
)];

/// Preventable damage to a creature you control from a source you control (or own outside the battlefield/stack).
fn applies(game: &Game, cx: &StaticCx, ev: &Event) -> bool {
    if !cx.preventable(ev, false) {
        return false;
    }
    let (Some(target), Some(source)) = (ev.target, ev.source) else { return false };
    if game.obj(target).zone != Zone::Battlefield
        || !game.has_type(target, CardType::Creature)
        || game.obj(target).controller != cx.controller
    {
        return false;
    }
    let so = game.obj(source);
    let src_seat = if matches!(so.zone, Zone::Battlefield | Zone::Stack) || game.lookback.contains(&source) {
        so.controller
    } else {
        so.owner
    };
    src_seat == cx.controller
}

/// Prevents all of that damage.
fn replace(_game: &mut Game, cx: &StaticCx, ev: &mut Event) -> bool {
    cx.prevent(ev, i32::MAX);
    false
}
