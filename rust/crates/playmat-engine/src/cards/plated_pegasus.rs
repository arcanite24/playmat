//! Plated Pegasus: "Flash. Flying. If a spell would deal damage to a permanent or player, prevent 1 damage that
//! spell would deal to that permanent or player."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::replacement(
    "PlatedPegasus.PlatedPegasusEffect",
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

fn applies(game: &Game, cx: &StaticCx, ev: &Event) -> bool {
    cx.preventable(ev, false) && ev.source.is_some_and(|s| is_spell(game, s))
}

fn replace(_game: &mut Game, cx: &StaticCx, ev: &mut Event) -> bool {
    cx.prevent(ev, 1);
    false
}
