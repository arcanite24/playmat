//! Inzerva, Master of Insights: "-2: Look at the top two cards of each other player's library, then put any number of
//! them on the bottom of that library and the rest on top in any order. Scry 2."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("InzervaMasterOfInsights.InzervaMasterOfInsightsEffect", apply)];

/// Looks at the top two cards of each other player's library, puts any chosen number on the bottom in any order, and
/// puts the rest on top in any order.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let src = cx.source_id();
    let zcc = game.obj(src).zcc;
    let n = game.seats();
    let others: Vec<Seat> = (1..n)
        .map(|offset| (you + offset) % n)
        .filter(|&s| !game.player(s).lost)
        .collect();
    for opp in others {
        let cards: Vec<ObjId> = game.player(opp).library.iter().take(2).copied().collect();
        if cards.is_empty() {
            continue;
        }
        game.looked_at.push(crate::state::LookedAt { viewer: you, source: src, zcc, bare: false, cards: cards.clone() });
        let prompt = format!("Choose cards to put on the bottom of {}'s library", log::player(opp));
        game.set_card_prompt(&prompt, &cards);
        let to_bottom = choose_cards(game, d, you, &cards, &cards, 0, cards.len(), &prompt);
        game.card_prompt = None;
        let to_bottom = to_bottom?;
        if !put_on_library(game, d, you, &to_bottom, false, true) {
            return None;
        }
        let rest: Vec<ObjId> = cards.into_iter().filter(|c| !to_bottom.contains(c)).collect();
        if !put_on_library(game, d, you, &rest, true, true) {
            return None;
        }
    }
    Some(())
}
