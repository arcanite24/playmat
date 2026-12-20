//! Energy Storm: "Cumulative upkeep {1}. Prevent all damage that would be dealt by instant and sorcery spells.
//! Creatures with flying don't untap during their controllers' untap steps."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::replacement(
    "EnergyStorm.EnergyStormPreventionEffect",
    &[EventType::DamagePlayer, EventType::DamagePermanent],
    applies,
    replace,
)];

/// Preventable damage whose source is an instant or sorcery spell on the stack (or currently resolving).
fn applies(game: &Game, cx: &StaticCx, ev: &Event) -> bool {
    if !cx.preventable(ev, false) {
        return false;
    }
    let Some(s) = ev.source else { return false };
    let is_spell = game.obj(s).zone == Zone::Stack
        && (game.resolving_item.as_ref().is_some_and(|i| i.card == s && i.ability.is_none())
            || game.stack.iter().any(|i| i.card == s && i.ability.is_none()));
    is_spell && (game.has_type(s, CardType::Instant) || game.has_type(s, CardType::Sorcery))
}

/// Prevents all damage from the spell.
fn replace(_game: &mut Game, cx: &StaticCx, ev: &mut Event) -> bool {
    cx.prevent(ev, i32::MAX);
    false
}
