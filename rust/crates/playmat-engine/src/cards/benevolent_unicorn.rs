//! Benevolent Unicorn: "If a spell would deal damage to a permanent or player, it deals that much damage minus 1 to
//! that permanent or player instead."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::replacement(
    "BenevolentUnicorn.BenevolentUnicornEffect",
    &[EventType::DamagePlayer, EventType::DamagePermanent],
    applies,
    replace,
)];

/// True when the damage source is a spell currently on or resolving from the stack.
fn is_spell(game: &Game, s: ObjId) -> bool {
    if game.resolving_item.as_ref().is_some_and(|i| i.card == s && i.ability.is_none() && i.delayed.is_none()) {
        return true;
    }
    game.obj(s).zone == Zone::Stack
        && game.stack.iter().any(|i| i.card == s && i.ability.is_none() && i.delayed.is_none())
}

fn applies(game: &Game, _cx: &StaticCx, ev: &Event) -> bool {
    ev.source.is_some_and(|s| is_spell(game, s))
}

fn replace(_game: &mut Game, _cx: &StaticCx, ev: &mut Event) -> bool {
    ev.amount = ev.amount.saturating_sub(1);
    false
}
