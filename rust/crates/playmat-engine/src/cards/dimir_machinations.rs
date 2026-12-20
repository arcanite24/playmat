//! Dimir Machinations: "Look at the top three cards of target player's library. Exile any number of those cards,
//! then put the rest back in any order."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("DimirMachinations.DimirMachinationsEffect", apply)];

/// shows the top three cards of target player's library, exiles any chosen number, and reorders the rest on top
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let Some(target_player) = cx.player(0) else { return Some(()) };
    let cards: Vec<ObjId> = game.player(target_player).library.iter().take(3).copied().collect();
    if cards.is_empty() {
        return Some(());
    }
    game.set_card_prompt("cards to exile", &cards);
    let to_exile = choose_cards(game, d, you, &cards, &cards, 0, usize::MAX, "");
    game.card_prompt = None;
    let to_exile = to_exile?;
    for &c in &to_exile {
        game.move_to(c, Zone::Exile);
    }
    let rest: Vec<ObjId> = cards.into_iter().filter(|c| !to_exile.contains(c)).collect();
    if !put_on_library(game, d, you, &rest, true, true) {
        return None;
    }
    Some(())
}
