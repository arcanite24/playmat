//! Telemin Performance: "Target opponent reveals cards from the top of their library until they reveal a creature
//! card. That player puts all noncreature cards revealed this way into their graveyard, then you put the creature card
//! onto the battlefield under your control."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("TeleminPerformance.TeleminPerformanceEffect", apply)];

/// Reveals cards from the top of target opponent's library until a creature card is revealed, moves the noncreature
/// cards to their graveyard, then puts the creature card onto the battlefield under your control.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let Some(opp) = cx.player(0) else { return Some(()) };
    let library = game.player(opp).library.clone();
    let mut noncreatures = Vec::new();
    let mut creature = None;
    for card in library {
        if game.has_type(card, CardType::Creature) {
            creature = Some(card);
            break;
        }
        noncreatures.push(card);
    }
    for card in noncreatures {
        game.move_to(card, Zone::Graveyard);
    }
    if let Some(card) = creature {
        if game.obj(card).zone == Zone::Library {
            put_onto_battlefield(game, d, card, you);
            if d.stopped() {
                return None;
            }
        }
    }
    Some(())
}
