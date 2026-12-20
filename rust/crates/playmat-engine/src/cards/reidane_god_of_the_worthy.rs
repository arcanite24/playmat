//! Reidane, God of the Worthy // Valkmira, Protector's Shield:
//! Front: "Noncreature spells your opponents cast with mana value 4 or greater cost {2} more to cast."
//! Back: "If a source an opponent controls would deal damage to you or a permanent you control, prevent 1 of that
//! damage."

use super::*;
use crate::card::ManaCost;

pub const HANDLERS: &[Handler] = &[
    Handler::cost(
        "ReidaneGodOfTheWorthy.ReidaneGodOfTheWorthyCostEffect",
        CostKind::Increase,
        cost_applies,
        two_more,
    ),
    Handler::replacement(
        "ReidaneGodOfTheWorthy.ValkmiraProtectorsShieldPreventionEffect",
        &[EventType::DamagePlayer, EventType::DamagePermanent],
        prevent_applies,
        prevent_one,
    ),
];

/// Noncreature spells your opponents cast with mana value 4 or greater.
fn cost_applies(_game: &Game, cx: &StaticCx, of: &CostCx) -> bool {
    of.ability.is_none()
        && cx.opponent(of.seat)
        && !of.face.types.contains(&CardType::Creature)
        && of.face.mana_value() >= 4
}

fn two_more(_game: &Game, _cx: &StaticCx, _of: &CostCx, cost: &mut ManaCost) {
    cost.generic += 2;
}

/// Preventable damage from a source an opponent controls to you or a permanent you control.
fn prevent_applies(game: &Game, cx: &StaticCx, ev: &Event) -> bool {
    if !cx.preventable(ev, false) {
        return false;
    }
    let Some(src) = ev.source else { return false };
    if !cx.opponent(game.obj(src).controller) {
        return false;
    }
    match ev.kind {
        EventType::DamagePlayer => ev.player == cx.controller,
        EventType::DamagePermanent => ev
            .target
            .is_some_and(|t| game.obj(t).zone == Zone::Battlefield && game.obj(t).controller == cx.controller),
        _ => false,
    }
}

fn prevent_one(_game: &mut Game, cx: &StaticCx, ev: &mut Event) -> bool {
    cx.prevent(ev, 1);
    false
}
