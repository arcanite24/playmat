//! Truth or Tale: "Reveal the top five cards of your library and separate them into two piles. An opponent chooses one
//! of those piles. Put a card from the chosen pile into your hand, then put all other cards revealed this way on the
//! bottom of your library in any order."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("TruthOrTale.TruthOrTaleEffect", apply)];

/// Reveals the top five cards of the controller's library, splits them into two piles, has an opponent choose a pile,
/// puts one card from that pile into hand, and puts the remaining revealed cards on the bottom in any order.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let cards: Vec<ObjId> = game.player(you).library.iter().take(5).copied().collect();
    let opps = game.opponents_of(you);
    let opponent = if opps.len() == 1 {
        Some(opps[0])
    } else if opps.is_empty() {
        None
    } else {
        choose_target(game, d, you, &TargetDef::TargetOpponent, Some(cx.source_id()), "", false)?.first().and_then(
            |t| {
                if let Target::Player(p) = t {
                    Some(*p)
                } else {
                    None
                }
            },
        )
    };
    let Some(opp) = opponent else { return Some(()) };
    let pile1 = if !cards.is_empty() {
        game.set_card_prompt("cards to put in the first pile", &cards);
        let chosen = choose_cards(game, d, you, &cards, &cards, 0, cards.len(), "cards to put in the first pile")?;
        game.card_prompt = None;
        chosen
    } else {
        Vec::new()
    };
    let pile2: Vec<ObjId> = cards.iter().copied().filter(|c| !pile1.contains(c)).collect();
    let msg = format!("Choose a pile for {} to choose a card from.", log::player(you));
    let chose_first = ask_choice_bool(game, d, opp, msg, "Pile 1", "Pile 2")?;
    let chosen_pile = if chose_first { &pile1 } else { &pile2 };
    let mut remaining = cards;
    if !chosen_pile.is_empty() {
        game.set_card_prompt("card to put into your hand", chosen_pile);
        let picked = choose_cards(game, d, you, chosen_pile, chosen_pile, 1, 1, "card to put into your hand")?;
        game.card_prompt = None;
        if let Some(&card) = picked.first() {
            remaining.retain(|&c| c != card);
            game.move_to(card, Zone::Hand);
        }
    }
    if !put_on_library(game, d, you, &remaining, false, true) {
        return None;
    }
    Some(())
}
