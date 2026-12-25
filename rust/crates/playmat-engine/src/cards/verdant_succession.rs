//! Verdant Succession: "Whenever a green nontoken creature dies, that creature's controller may search their library
//! for a card with the same name as that creature, put it onto the battlefield, then shuffle."

use super::*;
use crate::card::{Filter, Pred};

pub const HANDLERS: &[Handler] = &[
    Handler::trigger(
        "VerdantSuccession.VerdantSuccessionTriggeredAbility",
        "new DiesCreatureTriggeredAbility(new VerdantSuccessionEffect(), true, StaticFilters.FILTER_CREATURE_NON_TOKEN, true)",
        is_green,
    ),
    Handler::effect("VerdantSuccession.VerdantSuccessionEffect", search_same_name),
];

fn is_green(game: &Game, item: &StackItem) -> bool {
    if game.resolving_item.as_ref().is_some_and(|r| r.card == item.card && r.ability == item.ability) {
        return true;
    }
    let Some((died, _)) = item.died else { return false };
    game.colors(died).contains(&Color::G)
}

fn search_same_name(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some((died, ctrl)) = cx.item.died else { return Some(()) };
    if game.player(ctrl).lost {
        return Some(());
    }
    let name = game.obj(died).name().to_string();
    if name.is_empty() {
        return Some(());
    }
    let filter = Filter::of(vec![Pred::Name { n: name }]);
    let chosen = search_library(game, d, ctrl, &filter, 0, 1, cx.source_id())?;
    let mut moved = false;
    if let Some(&card) = chosen.first() {
        if game.obj(card).zone == Zone::Library {
            enter_battlefield(game, d, card, ctrl, false);
            if d.stopped() {
                return None;
            }
            moved = game.obj(card).zone == Zone::Battlefield;
        }
    }
    if moved {
        let mut library = std::mem::take(&mut game.player_mut(ctrl).library);
        game.rng.shuffle(&mut library);
        game.player_mut(ctrl).library = library;
    }
    Some(())
}
