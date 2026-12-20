//! Necromancer's Magemark: "Enchant creature. Creatures you control that are enchanted get +1/+1. If a creature you
//! control that's enchanted would die, return it to its owner's hand instead."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::replacement(
    "NecromancersMagemark.NecromancersMagemarkEffect",
    &[EventType::ZoneChange],
    applies,
    replace,
)];

/// Matches an enchanted creature you control moving from the battlefield to a graveyard.
fn applies(game: &Game, cx: &StaticCx, ev: &Event) -> bool {
    if ev.from != Some(Zone::Battlefield) || ev.to != Some(Zone::Graveyard) {
        return false;
    }
    let Some(id) = ev.target else { return false };
    game.obj(id).controller == cx.controller
        && game.has_type(id, CardType::Creature)
        && game.attachments(id).any(|a| game.has_subtype(a, "Aura"))
}

/// Redirects the dying creature to its owner's hand instead.
fn replace(_game: &mut Game, _cx: &StaticCx, ev: &mut Event) -> bool {
    ev.to = Some(Zone::Hand);
    false
}
