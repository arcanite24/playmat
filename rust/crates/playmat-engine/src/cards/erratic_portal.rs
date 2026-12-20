//! Erratic Portal: "{1}, {T}: Return target creature to its owner's hand unless its controller pays {1}."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("ErraticPortal.ErraticPortalEffect", apply)];

/// Asks target creature's controller whether to pay {1}; if not paid, returns that creature to its owner's hand.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(creature) = cx.obj(0) else { return Some(()) };
    if game.obj(creature).zone != Zone::Battlefield {
        return Some(());
    }
    let payer = game.obj(creature).controller;
    let cost = crate::card::ManaCost::parse("{1}").ok()?;
    let message = format!("Pay {{1}}? (Otherwise {} will be returned to its owner's hand)", game.obj(creature).name());
    let mut paid = false;
    if choose_use(game, d, payer, &message)? {
        paid = pay_mana(game, d, payer, &cost);
        if d.stopped() {
            return None;
        }
    }
    if !paid && game.obj(creature).zone == Zone::Battlefield {
        game.move_to(creature, Zone::Hand);
    }
    Some(())
}
