//! Megatherium: "Trample. When Megatherium enters, sacrifice it unless you pay {1} for each card in your hand."

use super::*;
use crate::card::ManaCost;

pub const HANDLERS: &[Handler] = &[Handler::effect("Megatherium.MegatheriumEffect", apply)];

/// Offers to pay {1} for each card in the controller's hand; otherwise sacrifices Megatherium.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let n = game.player(you).hand.len() as u32;
    let mana = ManaCost { generic: n, text: format!("{{{n}}}"), ..ManaCost::default() };
    let cost = vec![CostDef::ManaCost { cost: mana.text.clone() }];
    let reason = "sacrifice it unless you pay {1} for each card in your hand";
    if !pay_unless(game, d, you, cx.source_id(), &cost, Some(reason))? && cx.source_on_battlefield(game) {
        sacrifice(game, cx.source_id());
    }
    Some(())
}
