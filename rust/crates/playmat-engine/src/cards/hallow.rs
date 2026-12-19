//! Hallow: "Prevent all damage target spell would deal this turn. You gain life equal to the damage prevented this
//! way."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::replacement(
    "Hallow.HallowPreventDamageByTargetEffect",
    &[EventType::DamagePlayer, EventType::DamagePermanent],
    applies,
    replace,
)
.args(&["duration"])];

/// Preventable damage from the targeted spell while it remains the same object on the stack.
fn applies(game: &Game, cx: &StaticCx, ev: &Event) -> bool {
    if !cx.preventable(ev, false) {
        return false;
    }
    let Some(spell) = cx.target_obj(game, 0) else {
        return false;
    };
    ev.source == Some(spell)
}

/// Prevents all of that damage and gains the controller that much life.
fn replace(game: &mut Game, cx: &StaticCx, ev: &mut Event) -> bool {
    let prevented = cx.prevent(ev, i32::MAX);
    if prevented > 0 {
        gain_life(game, cx.controller, prevented);
    }
    true
}
