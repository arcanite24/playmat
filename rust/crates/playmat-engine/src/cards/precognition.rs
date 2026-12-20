//! Precognition: "At the beginning of your upkeep, you may look at the top card of target opponent's library. If you
//! do, you may put that card on the bottom of that player's library."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("Precognition.PrecognitionEffect", apply)];

/// Lets you look at the top card of target opponent's library and optionally put it on the bottom of that library.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(opp) = cx.player(0) else { return Some(()) };
    let controller = cx.controller();
    let Some(top) = game.player(opp).library.first().copied() else { return Some(()) };
    log::inform(game, format!("Precognition: {} looks at {}", log::player(controller), log::object(game, top)));
    if choose_use(game, d, controller, "Put that card on the bottom of its owner's library?")? {
        to_library(game, top, false);
    } else {
        log::inform(game, format!("{} puts the card back on top of the library.", log::player(controller)));
    }
    Some(())
}
