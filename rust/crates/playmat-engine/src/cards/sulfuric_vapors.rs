//! Sulfuric Vapors: "If a red spell would deal damage to a permanent or player, it deals that much damage plus 1 to
//! that permanent or player instead."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::replacement(
    "SulfuricVapors.SulfuricVaporsEffect",
    &[EventType::DamagePermanent, EventType::DamagePlayer],
    applies,
    replace,
)];

fn applies(game: &Game, _cx: &StaticCx, ev: &Event) -> bool {
    let Some(src) = ev.source else { return false };
    game.stack.iter().any(|i| i.card == src && i.ability.is_none()) && game.colors(src).contains(&Color::R)
}

fn replace(_game: &mut Game, _cx: &StaticCx, ev: &mut Event) -> bool {
    ev.amount = ev.amount.saturating_add(1);
    false
}
