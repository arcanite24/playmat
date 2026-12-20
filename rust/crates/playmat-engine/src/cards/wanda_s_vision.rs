//! Wanda's Vision: "Whenever you cast your second spell each turn, exile cards from the top of your library until you
//! exile a nonland card. You may cast that card without paying its mana cost."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("WandasVision.WandasVisionEffect", apply)];

/// Exiles cards from the top of your library until a nonland card is exiled, then lets you cast that card without
/// paying its mana cost.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let mut hit = None;
    for card in game.player(you).library.clone() {
        game.move_to(card, Zone::Exile);
        if !game.has_type(card, CardType::Land) {
            hit = Some(card);
            break;
        }
    }
    if let Some(card) = hit {
        if game.obj(card).zone == Zone::Exile {
            super::breaching_dragonstorm::cast_for_free(game, d, you, card, |_, _| true)?;
        }
    }
    Some(())
}
