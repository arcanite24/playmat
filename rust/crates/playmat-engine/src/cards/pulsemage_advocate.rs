//! Pulsemage Advocate: "{T}: Return three target cards from an opponent's graveyard to their hand. Return target
//! creature card from your graveyard to the battlefield."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("PulsemageAdvocate.PulsemageAdvocateEffect", apply)];

/// Returns the targeted opponent graveyard cards to their owner's hand, then returns the targeted creature card from
/// the controller's graveyard to the battlefield.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    for card in cx.objs(0) {
        if game.obj(card).zone == Zone::Graveyard {
            game.move_to(card, Zone::Hand);
        }
    }
    if let Some(card) = cx.obj(1) {
        if game.obj(card).zone == Zone::Graveyard && game.obj(card).owner == you {
            put_onto_battlefield(game, d, card, you);
        }
    }
    Some(())
}
