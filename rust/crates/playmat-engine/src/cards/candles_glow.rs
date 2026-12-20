//! Candles' Glow: "Prevent the next 3 damage that would be dealt to any target this turn. You gain life equal to the
//! damage prevented this way."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::replacement(
    "CandlesGlow.CandlesGlowPreventDamageTargetEffect",
    &[EventType::DamagePlayer, EventType::DamagePermanent],
    applies,
    replace,
)
.args(&["duration"])];

/// Preventable damage to the target (player or permanent) while part of the 3-damage shield remains.
fn applies(game: &Game, cx: &StaticCx, ev: &Event) -> bool {
    let to_target = match ev.kind {
        EventType::DamagePlayer => cx.target_player(0) == Some(ev.player),
        EventType::DamagePermanent => ev.target.is_some() && cx.target_obj(game, 0) == ev.target,
        _ => false,
    };
    to_target && cx.preventable(ev, false) && cx.left(game, 3) > 0
}

/// Prevent up to the remaining shield amount, then gain that much life.
fn replace(game: &mut Game, cx: &StaticCx, ev: &mut Event) -> bool {
    let left = cx.left(game, 3);
    let prevented = cx.prevent(ev, left);
    cx.set_left(game, left - prevented);
    if prevented > 0 {
        gain_life(game, cx.controller, prevented);
    }
    false
}
