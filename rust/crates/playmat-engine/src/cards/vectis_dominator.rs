//! Vectis Dominator: "{T}: Tap target creature unless its controller pays 2 life."

use super::*;
use crate::card::CostDef;

pub const HANDLERS: &[Handler] = &[Handler::effect("VectisDominator.VectisDominatorEffect", apply)];

/// Offers the target creature's controller the option to pay 2 life; otherwise taps that creature.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(creature) = cx.obj(0) else { return Some(()) };
    if game.obj(creature).zone != Zone::Battlefield {
        return Some(());
    }
    let ctrl = game.obj(creature).controller;
    let name = game.obj(creature).name().to_string();
    let question = format!("Pay 2 life? (Otherwise {name} will be tapped)");
    let life_cost = CostDef::PayLifeCost { amount: 2 };
    let mut paid = false;
    if choose_use(game, d, ctrl, &question)? && can_pay_cost(game, ctrl, cx.source_id(), &life_cost) {
        paid = pay_cost(game, d, ctrl, cx.source_id(), &life_cost);
        if d.stopped() {
            return None;
        }
    }
    if !paid && game.obj(creature).zone == Zone::Battlefield {
        tap_as(game, creature, false);
    }
    Some(())
}
