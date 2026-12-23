//! Gisela, Blade of Goldnight: "Flying, first strike. If a source would deal damage to an opponent or a permanent an
//! opponent controls, that source deals double that damage to that player or permanent instead. If a source would deal
//! damage to you or a permanent you control, prevent half that damage, rounded up."

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::replacement(
        "GiselaBladeOfGoldnight.GiselaBladeOfGoldnightDoubleDamageEffect",
        &[EventType::DamagePlayer, EventType::DamagePermanent],
        double_applies,
        double_replace,
    ),
    Handler::replacement(
        "GiselaBladeOfGoldnight.GiselaBladeOfGoldnightPreventionEffect",
        &[EventType::DamagePlayer, EventType::DamagePermanent],
        prevent_applies,
        prevent_replace,
    ),
];

fn double_applies(game: &Game, cx: &StaticCx, ev: &Event) -> bool {
    match ev.kind {
        EventType::DamagePlayer => cx.opponent(ev.player),
        EventType::DamagePermanent => ev.target.is_some_and(|t| cx.opponent(game.obj(t).controller)),
        _ => false,
    }
}

fn double_replace(_game: &mut Game, _cx: &StaticCx, ev: &mut Event) -> bool {
    ev.amount = ev.amount.saturating_mul(2);
    false
}

fn prevent_applies(game: &Game, cx: &StaticCx, ev: &Event) -> bool {
    if !cx.preventable(ev, false) {
        return false;
    }
    match ev.kind {
        EventType::DamagePlayer => ev.player == cx.controller,
        EventType::DamagePermanent => ev.target.is_some_and(|t| game.obj(t).controller == cx.controller),
        _ => false,
    }
}

fn prevent_replace(_game: &mut Game, cx: &StaticCx, ev: &mut Event) -> bool {
    let amount = ev.amount.max(0);
    let half_up = (amount / 2) + (amount % 2);
    cx.prevent(ev, half_up);
    false
}
