//! Isengard Unleashed: "Damage can't be prevented this turn. If a source you control would deal damage this turn to an
//! opponent or a permanent an opponent controls, it deals triple that damage instead. Flashback {4}{R}{R}{R}"

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::replacement(
    "IsengardUnleashed.IsengardUnleashedTripleDamageEffect",
    &[EventType::DamagePlayer, EventType::DamagePermanent],
    applies,
    replace,
)];

/// `game.getControllerId(id)`: a spell's controller on the stack or resolving, else the object's controller.
fn source_controller(game: &Game, id: ObjId) -> Seat {
    game.stack
        .iter()
        .chain(game.resolving_item.iter())
        .find(|i| i.card == id && i.ability.is_none())
        .map_or(game.obj(id).controller, |i| i.controller)
}

/// Damage from a source you control to an opponent or a permanent an opponent controls.
fn applies(game: &Game, cx: &StaticCx, ev: &Event) -> bool {
    let Some(src) = ev.source else { return false };
    if source_controller(game, src) != cx.controller {
        return false;
    }
    match ev.kind {
        EventType::DamagePlayer => cx.opponent(ev.player),
        EventType::DamagePermanent => {
            ev.target.is_some_and(|t| game.obj(t).zone == Zone::Battlefield && cx.opponent(game.obj(t).controller))
        }
        _ => false,
    }
}

/// Triples the damage amount (`CardUtil.overflowMultiply(amount, 3)`).
fn replace(_game: &mut Game, _cx: &StaticCx, ev: &mut Event) -> bool {
    ev.amount = ev.amount.saturating_mul(3);
    false
}
