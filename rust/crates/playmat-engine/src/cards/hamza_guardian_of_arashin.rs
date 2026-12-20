//! Hamza, Guardian of Arashin: "This spell costs {1} less to cast for each creature you control with a +1/+1 counter
//! on it. Creature spells you cast cost {1} less to cast for each creature you control with a +1/+1 counter on it."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::cost(
    "HamzaGuardianOfArashin.HamzaGuardianOfArashinEffect",
    CostKind::Reduce,
    applies,
    reduce,
)
.args(&["text"])];

/// Applies to creature spells cast by Hamza's controller while Hamza is on the battlefield.
fn applies(game: &Game, cx: &StaticCx, of: &CostCx) -> bool {
    game.obj(cx.source).zone == Zone::Battlefield
        && of.ability.is_none()
        && of.seat == cx.controller
        && of.face.is(CardType::Creature)
}

/// Reduces generic mana cost by the number of creatures the controller controls with a +1/+1 counter on them.
fn reduce(game: &Game, cx: &StaticCx, _of: &CostCx, cost: &mut ManaCost) {
    let count = game
        .battlefield
        .iter()
        .copied()
        .filter(|&id| {
            let o = game.obj(id);
            o.controller == cx.controller
                && !o.phased_out
                && game.has_type(id, CardType::Creature)
                && o.counter("+1/+1") > 0
        })
        .count() as u32;
    cost.generic = cost.generic.saturating_sub(count);
}
