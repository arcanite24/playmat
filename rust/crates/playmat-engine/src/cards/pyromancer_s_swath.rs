//! Pyromancer's Swath: "If an instant or sorcery source you control would deal damage to a permanent or player, it
//! deals that much damage plus 2 to that permanent or player instead. At the beginning of each end step, discard your
//! hand."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::replacement(
    "PyromancersSwath.PyromancersSwathReplacementEffect",
    &[EventType::DamagePermanent, EventType::DamagePlayer],
    applies,
    replace,
)];

/// `game.getControllerId(id)`: a spell's controller on the stack, else the object's controller.
fn source_controller(game: &Game, id: ObjId) -> Seat {
    game.stack.iter().find(|i| i.card == id && i.ability.is_none()).map_or(game.obj(id).controller, |i| i.controller)
}

/// Damage from an instant or sorcery source you control.
fn applies(game: &Game, cx: &StaticCx, ev: &Event) -> bool {
    let Some(s) = ev.source else { return false };
    source_controller(game, s) == cx.controller
        && (game.has_type(s, CardType::Instant) || game.has_type(s, CardType::Sorcery))
}

/// `CardUtil.overflowInc(amount, 2)`
fn replace(_game: &mut Game, _cx: &StaticCx, ev: &mut Event) -> bool {
    ev.amount = ev.amount.saturating_add(2);
    false
}
