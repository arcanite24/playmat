//! Sorin, Lord of Innistrad: "-6: Destroy up to three target creatures and/or other planeswalkers. Return each card
//! put into a graveyard this way to the battlefield under your control."

use super::*;

pub const HANDLERS: &[Handler] =
    &[Handler::effect("SorinLordOfInnistrad.SorinLordOfInnistradEffect", apply)];

/// Destroys up to three targeted creatures/planeswalkers, runs state-based actions, and returns each non-token card
/// put into a graveyard this way to the battlefield under your control.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let mut to_battlefield = Vec::new();
    for perm in cx.objs(0) {
        if game.obj(perm).zone != Zone::Battlefield {
            continue;
        }
        destroy_with(game, perm, true);
        if game.obj(perm).zone == Zone::Graveyard && !game.obj(perm).token {
            to_battlefield.push(perm);
        }
    }
    state_based_actions(game);
    for card in to_battlefield {
        if game.obj(card).zone == Zone::Graveyard {
            enter_battlefield(game, d, card, you, false);
            if d.stopped() {
                return None;
            }
        }
    }
    Some(())
}
