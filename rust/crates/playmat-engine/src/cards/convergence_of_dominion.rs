//! Convergence of Dominion: "Dynastic Command Node -- As long as you control your commander, activated abilities of
//! cards in your graveyard cost {2} less to activate. This effect can't reduce the mana in that ability's activation
//! cost to less than one mana."

use super::*;
use crate::card::ManaCost;

pub const HANDLERS: &[Handler] = &[Handler::cost(
    "ConvergenceOfDominion.ConvergenceOfDominionEffect",
    CostKind::Reduce,
    applies,
    two_less_not_below_one,
)];

/// Activated abilities of cards in your graveyard while you control your commander
fn applies(game: &Game, cx: &StaticCx, of: &CostCx) -> bool {
    if of.ability.is_none()
        || game.obj(of.card).zone != Zone::Graveyard
        || game.obj(of.card).owner != cx.controller
    {
        return false;
    }
    game.battlefield.iter().any(|&id| {
        let o = game.obj(id);
        !o.phased_out && o.controller == cx.controller && o.is_commander
    })
}

/// `CardUtil.calculateActualPossibleGenericManaReduction(mana, 2, 1)`: up to {2} off the generic mana, leaving at
/// least one mana in the cost
fn two_less_not_below_one(_: &Game, _: &StaticCx, _: &CostCx, cost: &mut ManaCost) {
    let non_generic = cost.colored.iter().sum::<u32>()
        + cost.colorless
        + cost.phyrexian.iter().sum::<u32>()
        + cost.hybrid.len() as u32
        + cost.mono.len() as u32
        + cost.mono_half.len() as u32
        + cost.snow;
    let keep = 1u32.saturating_sub(non_generic);
    let r = cost.generic.saturating_sub(keep).min(2);
    cost.generic -= r;
}
