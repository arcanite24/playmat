//! Mass Polymorph: "Exile all creatures you control, then reveal cards from the top of your library until you reveal
//! that many creature cards. Put all creature cards revealed this way onto the battlefield, then shuffle the rest of
//! the revealed cards into your library."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("MassPolymorph.MassPolymorphEffect", apply)];

/// Exiles all active creatures you control, reveals cards from the top of your library until that many creature
/// cards are revealed, puts those creature cards onto the battlefield, and shuffles your library.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let creatures: Vec<ObjId> = game
        .battlefield
        .iter()
        .copied()
        .filter(|&id| {
            let o = game.obj(id);
            !o.phased_out && o.controller == you && game.has_type(id, CardType::Creature)
        })
        .collect();
    let count = creatures.len();
    for id in creatures {
        if game.obj(id).zone == Zone::Battlefield {
            game.move_to(id, Zone::Exile);
        }
    }
    let mut revealed = Vec::new();
    let mut creature_cards = Vec::new();
    for card in game.player(you).library.clone() {
        revealed.push(card);
        if game.has_type(card, CardType::Creature) {
            creature_cards.push(card);
            if creature_cards.len() == count {
                break;
            }
        }
    }
    if !revealed.is_empty() {
        let zcc = game.obj(cx.source_id()).zcc;
        let cards = revealed.iter().map(|c| (*c, Zone::Library)).collect();
        game.revealed.push(crate::state::Revealed { source: cx.source_id(), zcc, paren: false, cards });
    }
    for card in creature_cards {
        if game.obj(card).zone == Zone::Library {
            let owner = game.obj(card).owner;
            enter_battlefield(game, d, card, owner, false);
            if d.stopped() {
                return None;
            }
        }
    }
    let mut library = std::mem::take(&mut game.player_mut(you).library);
    game.rng.shuffle(&mut library);
    game.player_mut(you).library = library;
    Some(())
}
