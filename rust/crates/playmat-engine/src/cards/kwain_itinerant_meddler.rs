//! Kwain, Itinerant Meddler: "{T}: Each player may draw a card, then each player who drew a card this way gains 1
//! life."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("KwainItinerantMeddler.KwainItinerantMeddlerEffect", apply)];

/// Lets each living player in turn order optionally draw a card, then each player who actually drew gains 1 life.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let controller = cx.controller();
    let seats = game.seats();
    let mut drew = Vec::new();
    for offset in 0..seats {
        let seat = (controller + offset) % seats;
        if game.player(seat).lost {
            continue;
        }
        if choose_use(game, d, seat, "Draw a card?")? {
            let before = game.player(seat).drawn;
            draw(game, seat, 1);
            if game.player(seat).drawn > before {
                drew.push(seat);
            }
        }
    }
    for seat in drew {
        gain_life(game, seat, 1);
    }
    Some(())
}
