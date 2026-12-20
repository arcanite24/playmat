//! Gloom: "White spells cost {3} more to cast. Activated abilities of white enchantments cost {3} more to activate."

use super::*;
use crate::card::ManaCost;

pub const HANDLERS: &[Handler] =
    &[Handler::cost("Gloom.GloomCostIncreaseEffect", CostKind::Increase, applies, more)];

/// An activated ability of a white enchantment on the battlefield.
fn applies(game: &Game, _cx: &StaticCx, of: &CostCx) -> bool {
    of.ability.is_some()
        && game.obj(of.card).zone == Zone::Battlefield
        && game.has_type(of.card, CardType::Enchantment)
        && game.colors(of.card).contains(&Color::W)
}

fn more(_: &Game, _: &StaticCx, _: &CostCx, cost: &mut ManaCost) {
    cost.generic += 3;
}
