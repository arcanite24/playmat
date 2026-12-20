//! Elenda and Azor: "Whenever Elenda and Azor attacks, you may pay {X}{W}{U}{B}. If you do, draw X cards."

use super::*;
use crate::card::ManaCost;

pub const HANDLERS: &[Handler] = &[Handler::effect("ElendaAndAzor.ElendaAndAzorEffect", apply)];

/// Prompts the controller to pay {X}{W}{U}{B}; if they announce X and pay the cost, draws X cards.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    if !choose_use(game, d, you, "Pay {X}{W}{U}{B}? If you do, draw X cards.")? {
        return Some(());
    }
    let x = loop {
        match ask(game, d, you, &Query::Amount { min: 0, max: i32::MAX }) {
            Answer::Int(n) if n >= 0 => break n,
            Answer::Stop => return None,
            _ => {}
        }
        if d.stopped() {
            return None;
        }
    };
    let mut cost = ManaCost::parse("{W}{U}{B}").ok()?;
    cost.generic = x as u32;
    if !pay_mana(game, d, you, &cost) {
        if d.stopped() {
            return None;
        }
        return Some(());
    }
    draw(game, you, x as usize);
    Some(())
}
