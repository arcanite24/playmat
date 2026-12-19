//! Barbed Wire: "At the beginning of each player's upkeep, Barbed Wire deals 1 damage to that player.
//! {2}: Prevent the next 1 damage that would be dealt by Barbed Wire this turn."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::replacement(
    "BarbedWire.BarbedWirePreventionEffect",
    &[EventType::DamagePlayer, EventType::DamagePermanent],
    applies,
    replace,
)];

/// Preventable damage from Barbed Wire while this 1-damage shield still has prevention left.
fn applies(game: &Game, cx: &StaticCx, ev: &Event) -> bool {
    cx.preventable(ev, false) && ev.source == Some(cx.source) && cx.left(game, 1) > 0
}

/// Consumes up to 1 damage of prevention from this resolved shield.
fn replace(game: &mut Game, cx: &StaticCx, ev: &mut Event) -> bool {
    let left = cx.left(game, 1);
    let prevented = cx.prevent(ev, left);
    cx.set_left(game, left - prevented);
    false
}
