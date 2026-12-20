//! Force of Nature: "Trample. At the beginning of your upkeep, Force of Nature deals 8 damage to you unless you pay
//! {G}{G}{G}{G}."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("ForceOfNature.ForceOfNatureEffect", apply)];

/// Offers to pay {G}{G}{G}{G}; if unpaid, Force of Nature deals 8 damage to its controller.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let cost = ManaCost::parse("{G}{G}{G}{G}").ok()?;
    let msg = "Pay {G}{G}{G}{G} to prevent Force of Nature from dealing 8 damage to you?";
    let paid = choose_use(game, d, you, msg)? && pay_mana(game, d, you, &cost);
    if d.stopped() {
        return None;
    }
    if !paid {
        deal_damage(game, cx.source_id(), Target::Player(you), 8, false);
    }
    Some(())
}
