//! Hasran Ogress: "Whenever Hasran Ogress attacks, it deals 3 damage to you unless you pay {2}."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("HasranOgress.HasranOgressEffect", apply)];

/// Offers to pay {2}; if declined or unpaid, deals 3 damage to the controller.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let controller = cx.controller();
    let msg = "Pay {2} to prevent Hasran Ogress from dealing 3 damage to you?";
    let paid = if choose_use(game, d, controller, msg)? {
        ManaCost::parse("{2}").is_ok_and(|cost| pay_mana(game, d, controller, &cost))
    } else {
        false
    };
    if !paid {
        deal_damage(game, cx.source_id(), Target::Player(controller), 3, false);
    }
    Some(())
}
