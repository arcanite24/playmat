//! Fire Servant: "If a red instant or sorcery spell you control would deal damage, it deals double that damage
//! instead."

use super::*;
use crate::card::Color;

pub const HANDLERS: &[Handler] = &[Handler::replacement(
    "FireServant.FireServantEffect",
    &[EventType::DamagePlayer, EventType::DamagePermanent],
    applies,
    replace,
)];

/// Damage from a red instant or sorcery spell you control on the stack (including while it is resolving).
fn applies(game: &Game, cx: &StaticCx, ev: &Event) -> bool {
    let Some(s) = ev.source else { return false };
    if game.obj(s).zone != Zone::Stack {
        return false;
    }
    let item = game
        .resolving_item
        .as_ref()
        .filter(|i| i.card == s && i.ability.is_none() && i.delayed.is_none())
        .or_else(|| game.stack.iter().rev().find(|i| i.card == s && i.ability.is_none() && i.delayed.is_none()));
    let Some(spell) = item else { return false };
    spell.controller == cx.controller
        && game.colors(s).contains(&Color::R)
        && (game.has_type(s, CardType::Instant) || game.has_type(s, CardType::Sorcery))
}

/// `CardUtil.overflowMultiply(event.getAmount(), 2)`
fn replace(_game: &mut Game, _cx: &StaticCx, ev: &mut Event) -> bool {
    ev.amount = ev.amount.saturating_mul(2);
    false
}
