//! Captain's Maneuver: "The next X damage that would be dealt to target creature, planeswalker, or player this turn
//! is dealt to another target creature, planeswalker, or player instead."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::replacement(
    "CaptainsManeuver.CaptainsManeuverEffect",
    &[EventType::DamagePlayer, EventType::DamagePermanent],
    applies,
    replace,
)
.on_start(record_x)];

fn record_x(game: &mut Game, _d: &mut dyn Decider, cx: &StaticCx) -> Option<Vec<(Target, u32)>> {
    let x = game.resolving_item.as_ref().map_or(0, |i| i.x);
    cx.set_left(game, x);
    Some(cx.targets.to_vec())
}

fn redirect_target(game: &Game, cx: &StaticCx) -> Option<Target> {
    cx.target_obj(game, 1)
        .filter(|&o| game.obj(o).zone == Zone::Battlefield)
        .map(Target::Obj)
        .or_else(|| cx.target_player(1).map(Target::Player))
}

fn applies(game: &Game, cx: &StaticCx, ev: &Event) -> bool {
    if cx.left(game, 0) <= 0 || ev.amount <= 0 {
        return false;
    }
    let matches_from = match ev.kind {
        EventType::DamagePlayer => cx.target_player(0) == Some(ev.player),
        EventType::DamagePermanent => ev.target.is_some_and(|t| cx.target_obj(game, 0) == Some(t)),
        _ => false,
    };
    matches_from && redirect_target(game, cx).is_some()
}

fn replace(game: &mut Game, cx: &StaticCx, ev: &mut Event) -> bool {
    let Some(to) = redirect_target(game, cx) else {
        return false;
    };
    let left = cx.left(game, 0);
    let redirected = ev.amount.clamp(0, left);
    if redirected <= 0 {
        return false;
    }
    ev.amount -= redirected;
    cx.set_left(game, left - redirected);
    let dmg_src = ev.source.unwrap_or(cx.source);
    deal_damage_with(game, None, dmg_src, to, redirected, ev.combat, !ev.preventable);
    ev.amount == 0
}
