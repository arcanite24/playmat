//! Guiding Spirit: "Flying. {T}: If the top card of target player's graveyard is a creature card, put that card on
//! top of that player's library."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("GuidingSpirit.GuidingSpiritEffect", apply)];

/// If the top card of the target player's graveyard is a creature card, puts it on top of that player's library.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(target) = cx.player(0) else { return Some(()) };
    if let Some(card) = game.player(target).graveyard.last().copied() {
        if game.has_type(card, CardType::Creature) {
            to_library(game, card, true);
        }
    }
    Some(())
}
