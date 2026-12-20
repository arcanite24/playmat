//! Awe Strike: "The next time target creature would deal damage this turn, prevent that damage. You gain life equal
//! to the damage prevented this way."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::replacement(
    "AweStrike.AweStrikeEffect",
    &[EventType::DamagePlayer, EventType::DamagePermanent],
    applies,
    replace,
)];

/// Preventable damage from the targeted creature while it is still that permanent on the battlefield, once.
fn applies(game: &Game, cx: &StaticCx, ev: &Event) -> bool {
    cx.preventable(ev, false)
        && cx.left(game, 1) > 0
        && cx.target_obj(game, 0).is_some_and(|o| game.obj(o).zone == Zone::Battlefield && ev.source == Some(o))
}

/// Prevents all of that damage, gains that much life, and marks this effect used.
fn replace(game: &mut Game, cx: &StaticCx, ev: &mut Event) -> bool {
    let prevented = cx.prevent(ev, i32::MAX);
    if prevented > 0 {
        gain_life(game, cx.controller, prevented);
    }
    cx.set_left(game, 0);
    false
}
