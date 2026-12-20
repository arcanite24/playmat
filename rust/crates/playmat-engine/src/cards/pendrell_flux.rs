//! Pendrell Flux: "Enchanted creature has 'At the beginning of your upkeep, sacrifice this creature unless you pay
//! its mana cost.'"

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("PendrellFlux.PendrellFluxEffect", apply)];

/// Offers to pay the creature's mana cost; if the controller declines or fails to pay, sacrifices the creature.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let src = cx.source_id();
    let message = format!("Pay {} mana cost ?", game.obj(src).name());
    let cost = game.obj(src).def.cost.clone();
    if choose_use(game, d, you, &message)? {
        let paid = pay_mana(game, d, you, &cost);
        if d.stopped() {
            return None;
        }
        if paid {
            return Some(());
        }
    }
    if game.obj(src).zone == Zone::Battlefield {
        sacrifice(game, src);
    }
    Some(())
}
