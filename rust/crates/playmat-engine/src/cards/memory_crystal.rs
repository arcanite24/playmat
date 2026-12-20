//! Memory Crystal: "Buyback costs cost {2} less."

use super::*;
use crate::card::ManaCost;

pub const HANDLERS: &[Handler] =
    &[Handler::cost("MemoryCrystal.MemoryCrystalSpellsCostReductionEffect", CostKind::Reduce, applies, reduce)];

/// Spells on the stack being cast with their buyback cost paid
fn applies(game: &Game, _cx: &StaticCx, of: &CostCx) -> bool {
    of.ability.is_none() && game.stack.iter().any(|i| i.card == of.card && i.ability.is_none() && i.buyback)
}

/// Reduce the spell's generic mana cost by up to {2}, bounded by the buyback ability's generic mana cost
fn reduce(_game: &Game, _cx: &StaticCx, of: &CostCx, cost: &mut ManaCost) {
    let amount = of
        .face
        .abilities
        .iter()
        .find_map(|a| match a {
            AbilityDef::BuybackAbility { cost: mana, .. } if !mana.is_empty() => {
                ManaCost::parse(mana).ok().map(|m| m.generic.min(2))
            }
            _ => None,
        })
        .unwrap_or(0);
    cost.generic = cost.generic.saturating_sub(amount);
}
