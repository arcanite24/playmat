//! Shimian Night Stalker: "{B}, {T}: All damage that would be dealt to you this turn by target attacking creature is
//! dealt to Shimian Night Stalker instead."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::replacement(
    "ShimianNightStalker.ShimianNightStalkerRedirectDamageEffect",
    &[EventType::DamagePlayer],
    applies,
    replace,
)];

/// Applies when the targeted creature would deal damage to the controller while this permanent is still a creature
/// on the battlefield.
fn applies(game: &Game, cx: &StaticCx, ev: &Event) -> bool {
    if ev.kind != EventType::DamagePlayer || ev.player != cx.controller || ev.amount <= 0 {
        return false;
    }
    let Some(src) = cx.target_obj(game, 0) else { return false };
    if ev.source != Some(src) {
        return false;
    }
    game.obj(cx.source).zone == Zone::Battlefield && game.has_type(cx.source, CardType::Creature)
}

/// Redirects the damage event to this creature.
fn replace(game: &mut Game, cx: &StaticCx, ev: &mut Event) -> bool {
    let Some(src) = ev.source else { return false };
    let amt = ev.amount;
    ev.amount = 0;
    deal_damage(game, src, Target::Obj(cx.source), amt, ev.combat);
    true
}
