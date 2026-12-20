//! `RecruiterEffect(filter)`: "search your library for any number of <filter>, reveal them,
//! then shuffle and put those cards on top in any order" (Dwarven Recruiter, Goblin Recruiter,
//! Scouting Trek).

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("RecruiterEffect", apply).args(&["filter"])];

/// Searches the controller's library for any number of cards matching the filter, reveals them,
/// shuffles the library, and puts the chosen cards on top in any order.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let Some(filter) = cx.filters.first() else { return Some(()) };
    let max = game.player(you).library.len();
    let cards = search_library(game, d, you, filter, 0, max, cx.source_id())?;
    if !cards.is_empty() {
        let zcc = game.obj(cx.source_id()).zcc;
        let shown: Vec<(ObjId, Zone)> = cards.iter().map(|c| (*c, game.obj(*c).zone)).collect();
        game.revealed.push(crate::state::Revealed {
            source: cx.source_id(),
            zcc,
            paren: false,
            cards: shown,
        });
    }
    let mut library = std::mem::take(&mut game.player_mut(you).library);
    game.rng.shuffle(&mut library);
    game.player_mut(you).library = library;
    if !cards.is_empty() && !put_on_library(game, d, you, &cards, true, true) {
        return None;
    }
    Some(())
}
