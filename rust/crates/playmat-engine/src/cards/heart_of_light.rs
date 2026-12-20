//! Heart of Light: "Enchant creature. Prevent all damage that would be dealt to and dealt by enchanted creature."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::replacement(
    "HeartOfLight.HeartOfLightEffect",
    &[EventType::DamagePlayer, EventType::DamagePermanent],
    applies,
    replace,
)];

/// Preventable damage dealt by or to the enchanted creature.
fn applies(game: &Game, cx: &StaticCx, ev: &Event) -> bool {
    if !cx.preventable(ev, false) {
        return false;
    }
    let Some(it) = game.attached(cx.source) else { return false };
    let by = ev.source == Some(it);
    let to = ev.kind == EventType::DamagePermanent && ev.target == Some(it);
    by || to
}

/// Prevents all of that damage.
fn replace(_game: &mut Game, cx: &StaticCx, ev: &mut Event) -> bool {
    cx.prevent(ev, i32::MAX);
    false
}
