//! Smeagol, Helpful Guide: "At the beginning of your end step, if a creature died under your control this turn, the
//! Ring tempts you. Whenever the Ring tempts you, target opponent reveals cards from the top of their library until
//! they reveal a land card. Put that card onto the battlefield tapped under your control and the rest into their
//! graveyard."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("SmeagolHelpfulGuide.SmeagolHelpfulGuideEffect", apply)];

/// Target opponent reveals cards from the top of their library until a land card is revealed, puts that land onto
/// the battlefield tapped under your control, and puts the rest into their graveyard.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let Some(opp) = cx.player(0) else { return Some(()) };
    let mut revealed = Vec::new();
    let mut land = None;
    for card in game.player(opp).library.clone() {
        revealed.push(card);
        if game.has_type(card, CardType::Land) {
            land = Some(card);
            break;
        }
    }
    if revealed.is_empty() {
        return Some(());
    }
    game.revealed.push(crate::state::Revealed {
        source: cx.source_id(),
        zcc: cx.source.1,
        paren: false,
        cards: revealed.iter().map(|&c| (c, Zone::Library)).collect(),
    });
    if let Some(land_id) = land {
        revealed.retain(|&c| c != land_id);
        game.entering_tapped = true;
        enter_battlefield(game, d, land_id, you, false);
        game.entering_tapped = false;
        if d.stopped() {
            return None;
        }
    }
    for card in revealed {
        if game.obj(card).zone == Zone::Library {
            game.move_to(card, Zone::Graveyard);
        }
    }
    Some(())
}
