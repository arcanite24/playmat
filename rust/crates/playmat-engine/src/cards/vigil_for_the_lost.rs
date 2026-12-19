//! Vigil for the Lost: "Whenever a creature you control dies, you may pay {X}. If you do, you gain X life."

use super::*;
use crate::card::ManaCost;

pub const HANDLERS: &[Handler] = &[Handler::effect("VigilForTheLost.VigilForTheLostEffect", apply)];

/// Announces X and attempts to pay {X}; if paid, the controller gains X life.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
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
    let cost = ManaCost { generic: x as u32, text: format!("{{{x}}}"), ..ManaCost::default() };
    if !pay_mana(game, d, you, &cost) {
        if d.stopped() {
            return None;
        }
        return Some(());
    }
    if x > 0 {
        gain_life(game, you, x);
    }
    Some(())
}
