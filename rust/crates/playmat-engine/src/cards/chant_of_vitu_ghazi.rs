//! Chant of Vitu-Ghazi: "Prevent all damage that would be dealt by creatures this turn. You gain life equal to the
//! damage prevented this way."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::replacement(
    "ChantOfVituGhazi.ChantOfVituGhaziPreventEffect",
    &[EventType::DamagePlayer, EventType::DamagePermanent],
    applies,
    replace,
)
.args(&["filter", "duration", "bool"])];

/// Applies to preventable damage (combat-only if `arg_bool(2)`) dealt by a permanent matching `filters[0]`.
fn applies(game: &Game, cx: &StaticCx, ev: &Event) -> bool {
    let only_combat = cx.arg_bool(2);
    let Some(src) = ev.source else { return false };
    cx.preventable(ev, only_combat) && ev.amount > 0 && cx.matches(game, 0, src)
}

/// Prevents all of the damage and has the controller gain that much life.
fn replace(game: &mut Game, cx: &StaticCx, ev: &mut Event) -> bool {
    let prevented = cx.prevent(ev, i32::MAX);
    if prevented > 0 {
        gain_life(game, cx.controller, prevented);
    }
    false
}
