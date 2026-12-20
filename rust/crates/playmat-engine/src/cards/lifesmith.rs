//! Lifesmith: "Whenever you cast an artifact spell, you may pay {1}. If you do, you gain 3 life."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("Lifesmith.LifesmithEffect", apply)];

/// Prompts directly to pay {1}; if paid, the controller gains 3 life.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let cost = ManaCost { generic: 1, ..ManaCost::default() };
    if pay_mana(game, d, you, &cost) {
        gain_life(game, you, 3);
    } else if d.stopped() {
        return None;
    }
    Some(())
}
