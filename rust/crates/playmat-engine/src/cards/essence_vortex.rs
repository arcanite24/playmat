//! Essence Vortex: "Destroy target creature unless its controller pays life equal to its toughness. A creature
//! destroyed this way can't be regenerated."

use super::*;
use crate::card::CostDef;

pub const HANDLERS: &[Handler] = &[Handler::effect("EssenceVortex.EssenceVortexEffect", apply)];

/// Offers the target creature's controller to pay life equal to its toughness; if they don't, destroys it with no
/// regeneration.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(target) = cx.obj(0) else { return Some(()) };
    if game.obj(target).zone != Zone::Battlefield {
        return Some(());
    }
    let controller = game.obj(target).controller;
    let amount = game.power_toughness(target).1.max(0);
    let cost = CostDef::PayLifeCost { amount };
    if can_pay_cost(game, controller, cx.source_id(), &cost)
        && pay_cost(game, d, controller, cx.source_id(), &cost)
    {
        return Some(());
    }
    destroy_with(game, target, false);
    Some(())
}
