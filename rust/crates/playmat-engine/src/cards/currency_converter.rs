//! Currency Converter: "Whenever you discard a card, you may exile that card from your graveyard."

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::effect("CurrencyConverter.CurrencyConverterExileEffect", apply),
    Handler::effect("CurrencyConverter.CurrencyConverterTokenEffect", make_token)
        .tokens(&["TreasureToken", "RogueToken"]),
];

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

/// Puts a card exiled with Currency Converter into its owner's graveyard; creates a Treasure if it's a land card,
/// else a 2/2 black Rogue creature token.
fn make_token(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let exiled: Vec<ObjId> = game
        .exile
        .iter()
        .copied()
        .filter(|&c| game.obj(c).exiled_with == Some(cx.source))
        .collect();
    if exiled.is_empty() {
        return Some(());
    }
    let card = if exiled.len() == 1 {
        exiled[0]
    } else {
        let chosen = choose_cards(game, d, you, &exiled, &exiled, 1, 1, "card exiled with this permanent")?;
        let Some(&c) = chosen.first() else { return Some(()) };
        c
    };
    let is_land = game.obj(card).def.is(CardType::Land);
    game.move_to(card, Zone::Graveyard);
    let idx = if is_land { 0 } else { 1 };
    if let Some(token) = cx.tokens.get(idx) {
        cx.create_tokens(game, d, token, 1);
    }
    Some(())
}
