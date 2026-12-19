//! Currency Converter: "Whenever you discard a card, you may exile that card from your graveyard."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("CurrencyConverter.CurrencyConverterExileEffect", apply)];

/// Exiles the discarded card from its owner's graveyard under Currency Converter's exile zone.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let Some(card) = cx.item.discarded else { return Some(()) };
    if game.obj(card).owner != you || game.obj(card).zone != Zone::Graveyard {
        return Some(());
    }
    game.move_to(card, Zone::Exile);
    if game.obj(card).zone == Zone::Exile {
        game.obj_mut(card).exiled_with = Some(cx.source);
    }
    Some(())
}
