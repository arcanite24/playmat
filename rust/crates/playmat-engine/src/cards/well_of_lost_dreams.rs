//! Well of Lost Dreams: "Whenever you gain life, you may pay {X}, where X is less than or equal to the amount of
//! life you gained. If you do, draw X cards."

use super::*;
use crate::card::ManaCost;

pub const HANDLERS: &[Handler] = &[Handler::effect("WellOfLostDreams.WellOfLostDreamsEffect", apply)];

/// Asks the controller to announce X up to the amount of life gained, pays {X}, and draws X cards if paid.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let amount = cx.item.x;
    if amount <= 0 {
        return Some(());
    }
    let x_value = loop {
        match ask(game, d, you, &Query::Amount { min: 0, max: amount }) {
            Answer::Int(n) if (0..=amount).contains(&n) => break n,
            Answer::Stop => return None,
            _ => {}
        }
        if d.stopped() {
            return None;
        }
    };
    if x_value > 0 {
        let cost = ManaCost { generic: x_value as u32, ..ManaCost::default() };
        if pay_mana(game, d, you, &cost) {
            if d.stopped() {
                return None;
            }
            log::inform(game, format!("{} payed {{{x_value}}}", log::player(you)));
            draw(game, you, x_value as usize);
        } else if d.stopped() {
            return None;
        }
    }
    Some(())
}
