//! Al-abara's Carpet: "{5}, {T}: Prevent all damage that would be dealt to you this turn by attacking creatures without
//! flying."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::replacement(
    "AlAbarasCarpet.AlAbarasCarpetEffect",
    &[EventType::DamagePlayer],
    applies,
    replace,
)];

/// Preventable damage to you from an attacking creature without flying (including LKI if it left combat).
fn applies(game: &Game, cx: &StaticCx, ev: &Event) -> bool {
    if ev.kind != EventType::DamagePlayer || !cx.preventable(ev, false) || ev.amount <= 0 || ev.player != cx.controller {
        return false;
    }
    let Some(src) = ev.source else { return false };
    let attacking = game.obj(src).attacking.is_some()
        || game.combat_groups.iter().any(|g| g.attacker == src && g.left.is_some());
    attacking && game.has_type(src, CardType::Creature) && !game.has_ability(src, &AbilityDef::FlyingAbility)
}

/// Prevent all of that damage.
fn replace(_game: &mut Game, cx: &StaticCx, ev: &mut Event) -> bool {
    cx.prevent(ev, i32::MAX);
    false
}
