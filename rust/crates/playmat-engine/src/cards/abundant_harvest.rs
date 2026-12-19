//! Abundant Harvest: "Choose land or nonland. Reveal cards from the top of your library until you reveal a card of
//! the chosen kind. Put that card into your hand and the rest on the bottom of your library in a random order."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("AbundantHarvest.AbundantHarvestEffect", apply)];

/// Choose land or nonland, reveal from the top until a matching card is found, put it into hand and the rest on the
/// bottom in a random order.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let land = ask_choice_bool(game, d, you, "Choose land or nonland".into(), "Land", "Nonland")?;
    let mut to_reveal: Vec<ObjId> = Vec::new();
    let mut to_hand: Option<ObjId> = None;
    for card in game.player(you).library.clone() {
        to_reveal.push(card);
        if game.has_type(card, CardType::Land) == land {
            to_hand = Some(card);
            break;
        }
    }
    if !to_reveal.is_empty() {
        let zcc = game.obj(cx.source_id()).zcc;
        let shown = to_reveal.iter().map(|c| (*c, Zone::Library)).collect();
        game.revealed.push(crate::state::Revealed { source: cx.source_id(), zcc, paren: false, cards: shown });
    }
    if let Some(card) = to_hand {
        to_reveal.retain(|c| *c != card);
        game.move_to(card, Zone::Hand);
    }
    if !put_on_library(game, d, you, &to_reveal, false, false) {
        return None;
    }
    Some(())
}
