//! Venture Forth: "Exile cards from the top of your library until you exile a land card. Put that card onto the
//! battlefield and the rest on the bottom of your library in a random order. Exile Venture Forth with three time
//! counters on it. Suspend 3-{1}{G}"

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("VentureForth.VentureForthEffect", apply)];

/// Exiles cards from the top of the library until a land card is exiled, puts that land onto the battlefield, and
/// puts the other exiled cards on the bottom of the library in a random order.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let mut rest = Vec::new();
    for card in game.player(you).library.clone() {
        game.move_to(card, Zone::Exile);
        if game.has_type(card, CardType::Land) {
            if game.obj(card).zone == Zone::Exile {
                put_onto_battlefield(game, d, card, you);
                if d.stopped() {
                    return None;
                }
            }
            break;
        }
        rest.push(card);
    }
    put_on_library(game, d, you, &rest, false, false);
    Some(())
}
