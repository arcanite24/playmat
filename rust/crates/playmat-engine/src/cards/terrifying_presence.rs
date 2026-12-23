//! Terrifying Presence: "Prevent all combat damage that would be dealt by creatures other than target creature
//! this turn." (`TerrifyingPresenceEffect`)

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::replacement(
    "TerrifyingPresence.TerrifyingPresenceEffect",
    &[EventType::DamagePlayer, EventType::DamagePermanent],
    applies,
    replace,
)];

fn applies(game: &Game, cx: &StaticCx, ev: &Event) -> bool {
    if !cx.preventable(ev, true) {
        return false;
    }
    let Some(src) = ev.source else { return false };
    let is_creature = if game.obj(src).zone == Zone::Battlefield {
        game.has_type(src, CardType::Creature)
    } else {
        game.obj(src).def.types.contains(&CardType::Creature)
    };
    is_creature && cx.target_obj(game, 0) != Some(src)
}

fn replace(_game: &mut Game, cx: &StaticCx, ev: &mut Event) -> bool {
    cx.prevent(ev, i32::MAX);
    false
}
