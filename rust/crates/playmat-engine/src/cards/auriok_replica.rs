//! Auriok Replica: "{W}, Sacrifice Auriok Replica: Prevent all damage a source of your choice would deal to you this
//! turn."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::replacement(
    "AuriokReplica.AuriokReplicaEffect",
    &[EventType::DamagePlayer, EventType::DamagePermanent],
    applies,
    replace,
)
.on_start(choose_source)];

/// Preventable damage to you from the chosen source, while that source is still the same object.
fn applies(game: &Game, cx: &StaticCx, ev: &Event) -> bool {
    let Some((Target::Obj(src), zcc)) = cx.targets.first() else { return false };
    cx.preventable(ev, false)
        && ev.kind == EventType::DamagePlayer
        && ev.player == cx.controller
        && ev.source == Some(*src)
        && game.obj(*src).zcc == *zcc
}

/// Prevent all of that damage.
fn replace(_game: &mut Game, cx: &StaticCx, ev: &mut Event) -> bool {
    cx.prevent(ev, i32::MAX);
    false
}
