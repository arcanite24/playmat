//! Empyrial Archangel: "Flying, shroud. All damage that would be dealt to you is dealt to Empyrial Archangel
//! instead."

use super::*;

pub const HANDLERS: &[Handler] =
    &[Handler::replacement("EmpyrialArchangel.EmpyrialArchangelEffect", &[EventType::DamagePlayer], applies, replace)];

/// Damage that would be dealt to Empyrial Archangel's controller.
fn applies(_game: &Game, cx: &StaticCx, ev: &Event) -> bool {
    ev.player == cx.controller
}

/// Redirects the damage to Empyrial Archangel while it is on the battlefield.
fn replace(game: &mut Game, cx: &StaticCx, ev: &mut Event) -> bool {
    if game.obj(cx.source).zone == Zone::Battlefield {
        redirect_damage(game, ev, cx.source);
    }
    true
}
