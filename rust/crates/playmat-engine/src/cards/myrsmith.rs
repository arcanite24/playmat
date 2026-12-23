//! Myrsmith: "Whenever you cast an artifact spell, you may pay {1}. If you do, create a 1/1 colorless Myr artifact
//! creature token."

use super::*;
use crate::card::ManaCost;

pub const HANDLERS: &[Handler] =
    &[Handler::effect("Myrsmith.MyrsmithEffect", apply).tokens(&["MyrToken"])];

fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let cost = ManaCost { generic: 1, ..ManaCost::default() };
    if !can_pay(game, you, &cost) {
        return Some(());
    }
    if !choose_use(game, d, you, "Pay {1} to create a 1/1 colorless Myr artifact creature token?")? {
        return Some(());
    }
    if pay_mana(game, d, you, &cost) {
        if let Some(token) = cx.tokens.first() {
            cx.create_tokens(game, d, token, 1);
            if d.stopped() {
                return None;
            }
        }
    } else if d.stopped() {
        return None;
    }
    Some(())
}
