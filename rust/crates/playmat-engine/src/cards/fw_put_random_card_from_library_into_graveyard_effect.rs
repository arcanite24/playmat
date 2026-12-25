//! PutRandomCardFromLibraryIntoGraveyardEffect: puts a random card matching `filter` from your library into your
//! graveyard.

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::effect("PutRandomCardFromLibraryIntoGraveyardEffect", apply).args(&["filter"]),
];

fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(filter) = cx.filters.first() else { return Some(()) };
    let you = cx.controller();
    let src = cx.source_id();

    let matches: Vec<ObjId> = game
        .player(you)
        .library
        .iter()
        .copied()
        .filter(|&id| game.filter_matches(filter, you, Some(src), id))
        .collect();

    if matches.is_empty() {
        return Some(());
    }

    let idx = if matches.len() > 1 { game.rng.next_int_bound(matches.len() as i32) as usize } else { 0 };
    let card = matches[idx];
    if log::kept(game) {
        log::inform(game, format!("{} puts a random card from their library into their graveyard.", log::player(you)));
    }
    game.move_to(card, Zone::Graveyard);
    Some(())
}
