//! Dark Sphere: "{T}, Sacrifice Dark Sphere: The next time a source of your choice would deal damage to you this
//! turn, prevent half that damage, rounded down."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::replacement(
    "DarkSphere.DarkSpherePreventionEffect",
    &[EventType::DamagePlayer],
    applies,
    replace,
)
.on_start(choose_source)];

fn applies(game: &Game, cx: &StaticCx, ev: &Event) -> bool {
    ev.kind == EventType::DamagePlayer
        && ev.player == cx.controller
        && cx.preventable(ev, false)
        && cx.left(game, 1) > 0
        && cx.target_obj(game, 0).is_some_and(|o| ev.source == Some(o))
}

fn replace(game: &mut Game, cx: &StaticCx, ev: &mut Event) -> bool {
    let half = ev.amount / 2;
    cx.prevent(ev, half);
    cx.set_left(game, 0);
    false
}
