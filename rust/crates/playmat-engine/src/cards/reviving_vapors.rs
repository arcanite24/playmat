//! Reviving Vapors: "Reveal the top three cards of your library and put one of them into your hand. You gain life
//! equal to that card's mana value. Put all other cards revealed this way into your graveyard."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("RevivingVapors.RevivingVaporsEffect", apply)];

/// Reveals the top three cards of the controller's library, puts one into hand while gaining life equal to its mana
/// value, and puts the remaining revealed cards into the graveyard.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let cards: Vec<ObjId> = game.player(you).library.iter().take(3).copied().collect();
    if cards.is_empty() {
        return Some(());
    }
    let zcc = game.obj(cx.source_id()).zcc;
    game.revealed.push(crate::state::Revealed {
        source: cx.source_id(),
        zcc,
        paren: false,
        cards: cards.iter().map(|c| (*c, Zone::Library)).collect(),
    });
    let picked = if cards.len() == 1 {
        Some(cards[0])
    } else {
        choose_cards(game, d, you, &cards, &cards, 1, 1, "")?.first().copied()
    };
    let mut rest = cards;
    if let Some(card) = picked {
        rest.retain(|c| *c != card);
        game.move_to(card, Zone::Hand);
        let mv = game.obj(card).def.mana_value() as i32;
        gain_life(game, you, mv);
    }
    for c in rest {
        if game.obj(c).zone == Zone::Library {
            game.move_to(c, Zone::Graveyard);
        }
    }
    Some(())
}
