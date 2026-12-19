//! Blind Fury: "All creatures lose trample until end of turn. If a creature would deal combat damage to a creature
//! this turn, it deals double that damage to that creature instead."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::replacement(
    "BlindFury.FurnaceOfRathEffect",
    &[EventType::DamagePermanent],
    applies,
    replace,
)];

/// Matches Java's `FurnaceOfRathEffect.applies`: combat damage to a permanent from a creature on the battlefield.
fn applies(game: &Game, _cx: &StaticCx, ev: &Event) -> bool {
    ev.combat
        && ev.source.is_some_and(|s| game.obj(s).zone == Zone::Battlefield && game.has_type(s, CardType::Creature))
}

/// `CardUtil.overflowMultiply(event.getAmount(), 2)`
fn replace(_game: &mut Game, _cx: &StaticCx, ev: &mut Event) -> bool {
    ev.amount = ev.amount.saturating_mul(2);
    false
}
