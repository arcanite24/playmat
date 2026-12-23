//! Manipulate Fate: "Search your library for three cards, exile them, then shuffle. Draw a card."

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::effect("ManipulateFate.ManipulateFateEffect", apply).filters(&["StaticFilters.FILTER_CARD"]),
];

fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let Some(filter) = cx.filters.first() else { return Some(()) };
    let found = search_library(game, d, you, filter, 3, 3, cx.source_id())?;
    for c in found {
        game.move_to(c, Zone::Exile);
    }
    let mut library = game.player(you).library.clone();
    game.rng.shuffle(&mut library);
    game.player_mut(you).library = library;
    draw(game, you, 1);
    Some(())
}
