//! Atla Palani, Nest Tender: "Whenever an Egg you control dies, reveal cards from the top of your library until you
//! reveal a creature card. Put that card onto the battlefield and the rest on the bottom of your library in a random
//! order."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("AtlaPalaniNestTender.AtlaPalaniNestTenderEffect", apply)];

/// Reveals from the top of the controller's library until a creature card is revealed, puts that card onto the
/// battlefield, reveals all seen cards, and puts the rest on the bottom of the library in a random order.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let library = game.player(you).library.clone();
    if library.is_empty() {
        return Some(());
    }
    let mut cards = Vec::new();
    let mut to_battlefield = None;
    for card in library {
        cards.push(card);
        if game.has_type(card, CardType::Creature) {
            to_battlefield = Some(card);
            break;
        }
    }
    let shown: Vec<(ObjId, Zone)> = cards.iter().map(|c| (*c, Zone::Library)).collect();
    if let Some(card) = to_battlefield {
        put_onto_battlefield(game, d, card, you);
        if d.stopped() {
            return None;
        }
    }
    let zcc = game.obj(cx.source_id()).zcc;
    game.revealed.push(crate::state::Revealed { source: cx.source_id(), zcc, paren: false, cards: shown });
    let rest: Vec<ObjId> = cards.into_iter().filter(|c| Some(*c) != to_battlefield).collect();
    if !rest.is_empty() && !put_on_library(game, d, you, &rest, false, false) {
        return None;
    }
    Some(())
}
