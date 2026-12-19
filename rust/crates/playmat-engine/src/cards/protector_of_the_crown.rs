//! Protector of the Crown: "When Protector of the Crown enters, you become the monarch. All damage that would be
//! dealt to you is dealt to Protector of the Crown instead."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::replacement(
    "ProtectorOfTheCrown.ProtectorOfTheCrownEffect",
    &[EventType::DamagePlayer],
    applies,
    replace,
)];

/// Damage that would be dealt to Protector of the Crown's controller while it is on the battlefield
fn applies(game: &Game, cx: &StaticCx, ev: &Event) -> bool {
    ev.kind == EventType::DamagePlayer && ev.player == cx.controller && game.obj(cx.source).zone == Zone::Battlefield
}

/// Redirects all of that damage to Protector of the Crown
fn replace(game: &mut Game, cx: &StaticCx, ev: &mut Event) -> bool {
    if game.obj(cx.source).zone != Zone::Battlefield {
        return false;
    }
    redirect_damage(game, ev, cx.source);
    true
}
