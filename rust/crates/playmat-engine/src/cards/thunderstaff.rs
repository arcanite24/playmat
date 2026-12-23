//! Thunderstaff: "As long as Thunderstaff is untapped, if a creature would deal combat damage to you, prevent 1 of
//! that damage."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::replacement(
    "Thunderstaff.ThunderstaffPreventionEffect",
    &[EventType::DamagePlayer],
    applies,
    replace,
)];

fn applies(game: &Game, cx: &StaticCx, ev: &Event) -> bool {
    if !cx.preventable(ev, true) || ev.player != cx.controller {
        return false;
    }
    let src_perm = game.obj(cx.source);
    if src_perm.zone != Zone::Battlefield || src_perm.tapped {
        return false;
    }
    let Some(dmg_src) = ev.source else { return false };
    game.obj(dmg_src).zone == Zone::Battlefield && game.has_type(dmg_src, CardType::Creature)
}

fn replace(_game: &mut Game, cx: &StaticCx, ev: &mut Event) -> bool {
    cx.prevent(ev, 1);
    false
}
