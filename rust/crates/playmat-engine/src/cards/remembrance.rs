//! Remembrance: "Whenever a nontoken creature you control dies, you may search your library for a card with the
//! same name as that creature, reveal it, and put it into your hand. If you do, shuffle your library."

use super::*;
use crate::card::{Filter, Pred};

pub const HANDLERS: &[Handler] = &[
    Handler::trigger(
        "Remembrance.RemembranceTriggeredAbility",
        "new DiesCreatureTriggeredAbility(new RemembranceEffect(), true, StaticFilters.FILTER_CONTROLLED_CREATURE_NON_TOKEN)",
        any_batch,
    ),
    Handler::effect("Remembrance.RemembranceEffect", apply),
];

/// Searches your library for a card with the same name as the creature that died, reveals it, puts it into your
/// hand, then shuffles your library.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let Some((died, _)) = cx.item.died else { return Some(()) };
    let o = game.obj(died);
    let name = o.lki_def.as_ref().unwrap_or(&o.def).name.clone();
    let filter = Filter::of(vec![Pred::Name { n: name }]);
    let found = search_library(game, d, you, &filter, 0, 1, cx.source_id())?;
    if let Some(&card) = found.first() {
        let from_zone = game.obj(card).zone;
        game.revealed.push(crate::state::Revealed {
            source: cx.source_id(),
            zcc: cx.source.1,
            paren: false,
            cards: vec![(card, from_zone)],
        });
        game.move_to(card, Zone::Hand);
    }
    let mut library = game.player(you).library.clone();
    game.rng.shuffle(&mut library);
    game.player_mut(you).library = library;
    Some(())
}
