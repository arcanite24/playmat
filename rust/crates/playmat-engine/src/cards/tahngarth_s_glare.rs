//! Tahngarth's Glare: "Look at the top three cards of target opponent's library, then put them back in any order.
//! That player looks at the top three cards of your library, then puts them back in any order."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("TahngarthsGlare.TahngarthsGlareEffect", apply)];

/// You look at the top three cards of target opponent's library and put them back on top in any order; then that
/// opponent does the same with the top three cards of your library.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let Some(opp) = cx.player(0) else { return Some(()) };
    if !look_and_put_back(game, d, you, opp) {
        return None;
    }
    if !look_and_put_back(game, d, opp, you) {
        return None;
    }
    Some(())
}

/// Shows the top three cards of `owner`'s library to `viewer` and puts them back on top in the order `viewer` chooses.
fn look_and_put_back(game: &mut Game, d: &mut dyn Decider, viewer: Seat, owner: Seat) -> bool {
    let cards: Vec<ObjId> = game.player(owner).library.iter().take(3).copied().collect();
    if cards.is_empty() {
        return true;
    }
    put_on_library(game, d, viewer, &cards, true, true)
}
