//! Absorbing Man and Titania: "Double all damage that creature sources you control would deal."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::replacement(
    "AbsorbingManAndTitania.AbsorbingManAndTitaniaEffect",
    &[EventType::DamagePlayer, EventType::DamagePermanent],
    applies,
    replace,
)];

/// Damage from a creature permanent you control (including one that just left the battlefield).
fn applies(game: &Game, cx: &StaticCx, ev: &Event) -> bool {
    let Some(s) = ev.source else { return false };
    let o = game.obj(s);
    (o.zone == Zone::Battlefield || game.lookback.contains(&s))
        && o.controller == cx.controller
        && game.has_type(s, CardType::Creature)
}

/// `CardUtil.overflowMultiply(event.getAmount(), 2)`
fn replace(_game: &mut Game, _cx: &StaticCx, ev: &mut Event) -> bool {
    ev.amount = ev.amount.saturating_mul(2);
    false
}
