//! Creative Technique: "Shuffle your library, then reveal cards from the top of it until you reveal a nonland card.
//! Exile that card and put the rest on the bottom of your library in a random order. You may cast the exiled card
//! without paying its mana cost."

use super::*;
use crate::card::PutCards;

pub const HANDLERS: &[Handler] = &[Handler::effect("CreativeTechnique.CreativeTechniqueEffect", apply)];

/// Shuffles the controller's library, reveals until a nonland card, exiles it, puts the rest on the bottom at random,
/// and offers to cast the exiled card without paying its mana cost.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let mut library = game.player(you).library.clone();
    game.rng.shuffle(&mut library);
    game.player_mut(you).library = library;
    let mut revealed = Vec::new();
    let mut to_cast = None;
    for card in game.player(you).library.clone() {
        revealed.push(card);
        if !game.has_type(card, CardType::Land) {
            to_cast = Some(card);
            break;
        }
    }
    if !revealed.is_empty() {
        let zcc = game.obj(cx.source_id()).zcc;
        let cards = revealed.iter().map(|c| (*c, Zone::Library)).collect();
        game.revealed.push(crate::state::Revealed { source: cx.source_id(), zcc, paren: false, cards });
    }
    if let Some(card) = to_cast {
        revealed.retain(|c| *c != card);
        game.move_to(card, Zone::Exile);
    }
    if !put_cards(game, d, you, &revealed, PutCards::BottomRandom) {
        return None;
    }
    if let Some(card) = to_cast {
        if game.obj(card).zone == Zone::Exile && !game.has_type(card, CardType::Land) {
            let message = format!("Cast spell without paying its mana cost ({})?", log::object(game, card));
            if choose_use(game, d, you, &message)? {
                cast_free(game, d, you, card);
                if d.stopped() {
                    return None;
                }
            }
        }
    }
    Some(())
}
