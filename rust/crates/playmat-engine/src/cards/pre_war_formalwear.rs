//! Pre-War Formalwear: "When Pre-War Formalwear enters, return target creature card with mana value 3 or less from
//! your graveyard to the battlefield and attach Pre-War Formalwear to it."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("PreWarFormalwear.PreWarFormalwerEffect", apply)];

/// Returns the targeted creature card from your graveyard to the battlefield and attaches Pre-War Formalwear to it.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(card) = cx.obj(0) else { return Some(()) };
    if game.obj(card).zone != Zone::Graveyard {
        return Some(());
    }
    let controller = cx.controller();
    enter_battlefield(game, d, card, controller, false);
    if d.stopped() {
        return None;
    }
    if game.obj(card).zone == Zone::Battlefield && cx.source_on_battlefield(game) {
        let card_zcc = game.obj(card).zcc;
        game.attach_to(cx.source_id(), card, card_zcc);
    }
    Some(())
}
