//! Inevitable Betrayal: "Search target opponent's library for a creature card, put that card onto the battlefield
//! under your control, then that player shuffles."

use super::*;
use crate::card::{Filter, Pred};

pub const HANDLERS: &[Handler] = &[Handler::effect("InevitableBetrayal.InevitableBetrayalEffect", apply)];

/// Searches the target opponent's library for a creature card, puts it onto the battlefield under the controller's
/// control, and shuffles that opponent's library.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let ctrl = cx.controller();
    let src = cx.source_id();
    let Some(opp) = cx.player(0) else {
        return Some(());
    };
    let filter = Filter(vec![Pred::Type { t: CardType::Creature }]);
    let found = search_other_library(game, d, ctrl, opp, &filter, src)?;
    if let Some(card) = found {
        if game.obj(card).zone == Zone::Library {
            enter_battlefield(game, d, card, ctrl, false);
        }
    }
    if game.player(opp).library.len() >= 2 {
        let mut lib = std::mem::take(&mut game.player_mut(opp).library);
        game.rng.shuffle(&mut lib);
        game.player_mut(opp).library = lib;
    }
    Some(())
}

/// Searches `owner`'s library on behalf of `searcher` for up to one card matching `filter`.
fn search_other_library(
    game: &mut Game,
    d: &mut dyn Decider,
    searcher: Seat,
    owner: Seat,
    filter: &Filter,
    source: ObjId,
) -> Option<Option<ObjId>> {
    if cards::cant_search_library(game, searcher, owner, source) {
        return Some(None);
    }
    let mut library = game.player(owner).library.clone();
    if let Some(n) = cards::search_limit(game, searcher, owner) {
        library.truncate(n);
    }
    let mut shown = library.clone();
    shown.sort_by(|a, b| game.obj(*a).name().cmp(game.obj(*b).name()));
    game.searching = Some((shown, Vec::new()));
    let possible: Vec<ObjId> =
        library.iter().copied().filter(|&c| game.filter_matches(filter, searcher, Some(source), c)).collect();
    let chosen = loop {
        match ask(game, d, searcher, &Query::Cards { objs: possible.clone(), required: false }) {
            Answer::Obj(o) if possible.contains(&o) => break Some(o),
            Answer::Stop => {
                game.searching = None;
                return None;
            }
            Answer::Bool(_) => break None,
            _ => {}
        }
        if d.stopped() {
            game.searching = None;
            return None;
        }
    };
    game.searching = None;
    let sources = game.trigger_sources();
    let fired = game.triggers(sources, |_, _, you, t| matches!(t, Trigger::OpponentSearchesLibrary) && you != searcher);
    game.pending.extend(fired);
    Some(chosen)
}
