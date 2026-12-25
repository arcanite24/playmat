//! Urban Retreat: "{2}, Return a tapped creature you control to its owner's hand: Put this card from your hand onto
//! the battlefield. Activate only as a sorcery."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("UrbanRetreat.UrbanRetreatEffect", apply)];

/// Puts this card from its controller's hand onto the battlefield if it is still that object in hand.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let card = cx.source_id();
    let o = game.obj(card);
    if o.zone == Zone::Hand && o.zcc == cx.source.1 {
        enter_battlefield(game, d, card, cx.controller(), false);
    }
    Some(())
}
