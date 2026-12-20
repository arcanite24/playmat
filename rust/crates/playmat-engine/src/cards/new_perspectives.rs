//! New Perspectives: "When New Perspectives enters the battlefield, draw three cards. As long as you have seven or
//! more cards in hand, you may pay {0} rather than pay cycling costs."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::cost(
    "NewPerspectives.NewPerspectivesCostModificationEffect",
    CostKind::Set,
    applies,
    zero_mana,
)];

/// Matches the controller's cycling abilities while they have seven or more cards in hand.
fn applies(game: &Game, cx: &StaticCx, of: &CostCx) -> bool {
    game.obj(cx.source).zone == Zone::Battlefield
        && of.seat == cx.controller
        && matches!(of.ability, Some(AbilityDef::CyclingAbility { .. }))
        && game.player(cx.controller).hand.len() >= 7
}

/// Sets the cycling mana cost to {0} while leaving the cycling discard cost intact.
fn zero_mana(_: &Game, _: &StaticCx, _: &CostCx, cost: &mut ManaCost) {
    *cost = ManaCost::default();
}
