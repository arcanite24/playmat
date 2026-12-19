//! Pariah's Shield: "All damage that would be dealt to you is dealt to equipped creature instead. Equip {3}"

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::replacement(
    "PariahsShield.PariahsShieldEffect",
    &[EventType::DamagePlayer],
    applies,
    replace,
)];

/// Damage to this Equipment's controller while it is attached to a permanent on the battlefield.
fn applies(game: &Game, cx: &StaticCx, ev: &Event) -> bool {
    ev.kind == EventType::DamagePlayer
        && ev.player == cx.controller
        && game.obj(cx.source).zone == Zone::Battlefield
        && game.attached(cx.source).is_some_and(|to| game.obj(to).zone == Zone::Battlefield)
}

/// Redirects the damage to the equipped creature.
fn replace(game: &mut Game, cx: &StaticCx, ev: &mut Event) -> bool {
    let Some(to) = game.attached(cx.source) else { return false };
    if game.obj(to).zone != Zone::Battlefield {
        return false;
    }
    redirect_damage(game, ev, to);
    true
}
