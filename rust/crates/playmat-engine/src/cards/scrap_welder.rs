//! Scrap Welder: "{T}, Sacrifice an artifact with mana value X: Return target artifact card with mana value less than X
//! from your graveyard to the battlefield. It gains haste until end of turn."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("ScrapWelder.ScrapWelderEffect", apply)];

/// Returns the target artifact card from the graveyard to the battlefield and gives it haste until end of turn.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let Some(card) = cx.obj(0) else { return Some(()) };
    if game.obj(card).zone != Zone::Graveyard {
        return Some(());
    }
    enter_battlefield(game, d, card, you, false);
    if d.stopped() {
        return None;
    }
    if game.obj(card).zone == Zone::Battlefield {
        grant(game, card, &AbilityDef::HasteAbility);
    }
    Some(())
}
