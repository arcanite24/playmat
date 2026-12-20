//! `PreventAllDamageToAndByAttachedEffect(duration, attachedDescription, onlyCombat)`:
//! "Prevent all [combat] damage that would be dealt to and dealt by enchanted creature."
//! (Gaseous Form, Ghostly Possession, Sandskin)

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::replacement(
    "PreventAllDamageToAndByAttachedEffect",
    &[EventType::DamagePlayer, EventType::DamagePermanent],
    applies,
    replace,
)
.args(&["while_on_battlefield", "text", "bool"])];

fn applies(game: &Game, cx: &StaticCx, ev: &Event) -> bool {
    let only_combat = cx.arg_bool(2);
    if !cx.preventable(ev, only_combat) {
        return false;
    }
    let Some(attached) = game.attached(cx.source) else {
        return false;
    };
    ev.source == Some(attached) || (ev.kind == EventType::DamagePermanent && ev.target == Some(attached))
}

fn replace(_: &mut Game, cx: &StaticCx, ev: &mut Event) -> bool {
    cx.prevent(ev, i32::MAX);
    false
}
