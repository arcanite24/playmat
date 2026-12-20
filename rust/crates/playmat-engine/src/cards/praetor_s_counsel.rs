//! Praetor's Counsel: "Return all cards from your graveyard to your hand. Exile Praetor's Counsel. You have no maximum
//! hand size for the rest of the game."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("PraetorsCounsel.PraetorsCounselEffect", apply)];

/// Returns all cards from the controller's graveyard to their hand.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let cards = game.player(cx.controller()).graveyard.clone();
    for c in cards {
        if game.obj(c).zone == Zone::Graveyard {
            game.move_to(c, Zone::Hand);
        }
    }
    Some(())
}
