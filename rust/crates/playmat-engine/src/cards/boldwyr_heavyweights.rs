//! Boldwyr Heavyweights: "When Boldwyr Heavyweights enters the battlefield, each opponent may search their library for
//! a creature card and put it onto the battlefield. Then each player who searched their library this way shuffles it."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("BoldwyrHeavyweights.BoldwyrHeavyweightsEffect", apply)
    .filters(&["StaticFilters.FILTER_CARD_CREATURE"])];

fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let filter = &cx.filters[0];
    let opponents = game.opponents_of(cx.controller());
    let mut searched = Vec::new();
    for opp in opponents {
        if choose_use(
            game,
            d,
            opp,
            "Search your library for a creature card and put it onto the battlefield?",
        )? {
            let chosen = search_library(game, d, opp, filter, 1, 1, cx.source_id())?;
            if let Some(&card) = chosen.first() {
                enter_battlefield(game, d, card, opp, false);
                if d.stopped() {
                    return None;
                }
                searched.push(opp);
            }
        }
    }
    for opp in searched {
        let mut library = game.player(opp).library.clone();
        game.rng.shuffle(&mut library);
        game.player_mut(opp).library = library;
    }
    Some(())
}
