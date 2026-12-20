//! Inquisitor's Flail: "If equipped creature would deal combat damage, it deals double that damage instead. If
//! another creature would deal combat damage to equipped creature, it deals double that damage to equipped creature
//! instead. Equip {2}"

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::replacement(
    "InquisitorsFlail.InquisitorsFlailEffect",
    &[EventType::DamagePermanent, EventType::DamagePlayer],
    applies,
    replace,
)];

/// Combat damage dealt by or to the equipped creature.
fn applies(game: &Game, cx: &StaticCx, ev: &Event) -> bool {
    if !ev.combat {
        return false;
    }
    let Some(attached) = game
        .obj(cx.source)
        .attached_to
        .filter(|(o, z)| game.obj(*o).zone == Zone::Battlefield && game.obj(*o).zcc == *z)
        .map(|(o, _)| o)
    else {
        return false;
    };
    ev.source == Some(attached) || ev.target == Some(attached)
}

/// Doubles the combat damage amount.
fn replace(_game: &mut Game, _cx: &StaticCx, ev: &mut Event) -> bool {
    ev.amount = ev.amount.saturating_mul(2);
    false
}
