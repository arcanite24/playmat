//! Stark's Ingenuity: "When this Aura enters, you may pay {X}. If you do, draw X cards."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("StarksIngenuity.StarksIngenuityEffect", apply)];

fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    if !choose_use(game, d, you, "Pay {X} to draw X cards?")? {
        return Some(());
    }
    let x = loop {
        match ask(game, d, you, &Query::Amount { min: 0, max: i32::MAX }) {
            Answer::Int(n) if n >= 0 => break n,
            Answer::Bool(false) => return Some(()),
            Answer::Stop => return None,
            _ => {}
        }
    };
    if x <= 0 {
        return Some(());
    }
    let cost = ManaCost { generic: x as u32, text: format!("{{{x}}}"), ..ManaCost::default() };
    if pay_mana(game, d, you, &cost) {
        dredge_or_draw(game, d, you, x as usize);
    }
    if d.stopped() {
        return None;
    }
    Some(())
}
