//! Stream of Thought: "Target player mills four cards. You shuffle up to four cards from your graveyard into your
//! library. Replicate {2}{U}{U}"

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("StreamOfThought.StreamOfThoughtEffect", apply)];

/// Lets the controller choose up to four cards from their graveyard and shuffles them into their library.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let gy = game.player(you).graveyard.clone();
    if gy.is_empty() {
        return Some(());
    }
    let chosen = choose_cards(game, d, you, &gy, &gy, 0, 4, "card in your graveyard")?;
    if chosen.is_empty() {
        return Some(());
    }
    for c in chosen {
        to_library(game, c, true);
    }
    let mut library = std::mem::take(&mut game.player_mut(you).library);
    game.rng.shuffle(&mut library);
    game.player_mut(you).library = library;
    Some(())
}
