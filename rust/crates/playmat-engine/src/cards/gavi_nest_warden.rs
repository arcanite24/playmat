//! Gavi, Nest Warden: "You may pay {0} rather than pay the cycling cost of the first card you cycle each turn."

use super::*;
use crate::card::ManaCost;

pub const HANDLERS: &[Handler] =
    &[Handler::cost("GaviNestWarden.CyclingZeroCostEffect", CostKind::MayFree, applies, set_zero)];

fn applies(game: &Game, cx: &StaticCx, of: &CostCx) -> bool {
    of.seat == cx.controller
        && of.ability.is_some_and(|a| matches!(a, AbilityDef::CyclingAbility { .. }))
        && !game.watch.cycled.iter().any(|&(s, _)| s == of.seat)
}

fn set_zero(_game: &Game, _cx: &StaticCx, _of: &CostCx, cost: &mut ManaCost) {
    *cost = ManaCost::default();
}
