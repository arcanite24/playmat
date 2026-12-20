//! Rise of the Hobgoblins: "When Rise of the Hobgoblins enters, you may pay {X}. If you do, create X 1/1 red and
//! white Goblin Soldier creature tokens."

use super::*;
use crate::card::ManaCost;

pub const HANDLERS: &[Handler] =
    &[Handler::effect("RiseOfTheHobgoblins.RiseOfTheHobgoblinsEffect", apply).tokens(&["GoblinSoldierToken"])];

/// Optionally asks whether to pay {X}, announces X, pays {X}, and creates X Goblin Soldier tokens if paid.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    // Matches XMage's RiseOfTheHobgoblins.java line 88 verbatim prompt text.
    if !choose_use(game, d, you, "Do you want to to pay {X}?")? {
        return Some(());
    }
    let cost_x = loop {
        match ask(game, d, you, &Query::Amount { min: 0, max: i32::MAX }) {
            Answer::Int(n) if n >= 0 => break n,
            Answer::Stop => return None,
            _ => {}
        }
        if d.stopped() {
            return None;
        }
    };
    let cost = ManaCost { generic: cost_x as u32, ..ManaCost::default() };
    if pay_mana(game, d, you, &cost) {
        if cost_x > 0 {
            cx.create_tokens(game, d, &cx.tokens[0], cost_x);
            if d.stopped() {
                return None;
            }
        }
    } else if d.stopped() {
        return None;
    }
    Some(())
}
