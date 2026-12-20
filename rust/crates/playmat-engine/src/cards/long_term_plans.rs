//! Long-Term Plans: "Search your library for a card, then shuffle and put that card third from the top."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("LongTermPlans.LongTermPlansEffect", apply)];

/// Searches the controller's library for a card, shuffles the library, then puts the found card third from the top (or
/// on the bottom if fewer than three cards remain).
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let found = search_library_cards(game, d, you, &Filter::default(), 0, 1, cx.source_id())?;
    let picked = found.first().copied();
    let mut library = std::mem::take(&mut game.player_mut(you).library);
    game.rng.shuffle(&mut library);
    if let Some(card) = picked {
        if let Some(pos) = library.iter().position(|c| *c == card) {
            library.remove(pos);
            let idx = 2.min(library.len());
            library.insert(idx, card);
        }
    }
    game.player_mut(you).library = library;
    Some(())
}
