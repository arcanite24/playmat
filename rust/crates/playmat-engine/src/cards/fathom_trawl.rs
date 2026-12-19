//! Fathom Trawl: "Reveal cards from the top of your library until you reveal three nonland cards. Put the nonland
//! cards revealed this way into your hand, then put the rest of the revealed cards on the bottom of your library in
//! any order."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("FathomTrawl.FathomTrawlEffect", apply)];

/// Reveals cards from the top of the library until three nonland cards are revealed, puts the nonland cards into hand,
/// and puts the revealed land cards on the bottom of the library in any order.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let controller = cx.controller();
    let library = game.player(controller).library.clone();
    let mut revealed = Vec::new();
    let mut nonlands = Vec::new();
    let mut lands = Vec::new();
    for c in library {
        revealed.push(c);
        if !game.has_type(c, CardType::Land) {
            nonlands.push(c);
            if nonlands.len() == 3 {
                break;
            }
        } else {
            lands.push(c);
        }
    }
    if !revealed.is_empty() {
        game.revealed.push(crate::state::Revealed {
            source: cx.source.0,
            zcc: cx.source.1,
            paren: false,
            cards: revealed.iter().map(|&c| (c, Zone::Library)).collect(),
        });
    }
    for c in nonlands {
        game.move_to(c, Zone::Hand);
    }
    if !put_on_library(game, d, controller, &lands, false, true) {
        return None;
    }
    Some(())
}
