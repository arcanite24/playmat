//! Pariah: "Enchant creature. All damage that would be dealt to you is dealt to enchanted creature instead."

use super::*;

pub const HANDLERS: &[Handler] =
    &[Handler::replacement("Pariah.PariahEffect", &[EventType::DamagePlayer], applies, replace)];

/// Damage that would be dealt to Pariah's controller.
fn applies(_game: &Game, cx: &StaticCx, ev: &Event) -> bool {
    ev.player == cx.controller
}

/// Redirects the damage to the enchanted creature while it is still on the battlefield; replaced either way.
fn replace(game: &mut Game, cx: &StaticCx, ev: &mut Event) -> bool {
    let attached = game
        .obj(cx.source)
        .attached_to
        .filter(|(o, z)| game.obj(*o).zone == Zone::Battlefield && game.obj(*o).zcc == *z)
        .map(|(o, _)| o);
    match attached {
        Some(o) => redirect_damage(game, ev, o),
        None => ev.amount = 0,
    }
    true
}
