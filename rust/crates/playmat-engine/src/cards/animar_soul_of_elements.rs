//! Animar, Soul of Elements: "Protection from white and from black. Whenever you cast a creature spell, put a +1/+1
//! counter on Animar, Soul of Elements. Creature spells you cast cost {1} less to cast for each +1/+1 counter on
//! Animar."

use super::*;
use crate::card::ManaCost;

pub const HANDLERS: &[Handler] =
    &[Handler::cost("AnimarSoulOfElements.AnimarCostReductionEffect", CostKind::Reduce, applies, reduce)];

/// Creature spells you cast
fn applies(_game: &Game, cx: &StaticCx, of: &CostCx) -> bool {
    of.ability.is_none() && of.seat == cx.controller && of.face.is(CardType::Creature)
}

/// {1} less for each +1/+1 counter on Animar
fn reduce(game: &Game, cx: &StaticCx, _of: &CostCx, cost: &mut ManaCost) {
    if game.obj(cx.source).zone != Zone::Battlefield {
        return;
    }
    let n = game.obj(cx.source).counter("+1/+1").max(0) as u32;
    cost.generic = cost.generic.saturating_sub(n);
}
