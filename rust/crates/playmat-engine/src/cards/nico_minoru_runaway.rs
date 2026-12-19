//! Nico Minoru, Runaway: "{2}{R}, {T}, Discard a card: Exile cards from the top of your library until you exile a
//! nonland card. You may cast that card without paying its mana cost."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("NicoMinoruRunaway.NicoMinoruRunawayEffect", apply)];

/// Exiles cards from the top of the controller's library until a nonland card is exiled, then offers to cast it
/// without paying its mana cost.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let mut hit = None;
    while let Some(card) = game.player(you).library.first().copied() {
        game.move_to(card, Zone::Exile);
        if !game.obj(card).is(CardType::Land) {
            hit = Some(card);
            break;
        }
    }
    if let Some(card) = hit {
        if game.obj(card).zone == Zone::Exile {
            let msg = format!("Cast spell without paying its mana cost ({})?", log::object(game, card));
            if choose_use(game, d, you, &msg)? {
                cast_free(game, d, you, card);
                if d.stopped() {
                    return None;
                }
            }
        }
    }
    Some(())
}
