//! Unifying Theory: "Whenever a player casts a spell, that player may pay {2}. If the player does, they draw a card."

use super::*;
use crate::card::ManaCost;

pub const HANDLERS: &[Handler] = &[Handler::effect("UnifyingTheory.UnifyingTheoryEffect", apply)];

/// Offers the target player the option to pay {2}; if they do, they draw a card.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(caster) = cx.player(0) else { return Some(()) };
    if choose_use(game, d, caster, "Pay {2} to draw a card?")? {
        let cost = ManaCost { generic: 2, text: "{2}".into(), ..ManaCost::default() };
        if pay_mana(game, d, caster, &cost) {
            draw(game, caster, 1);
        }
    }
    Some(())
}
