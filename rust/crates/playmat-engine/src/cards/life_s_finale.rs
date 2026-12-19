//! Life's Finale: "Destroy all creatures, then search target opponent's library for up to three creature cards and
//! put them into their graveyard. Then that player shuffles."

use super::*;
use crate::card::{Filter, Pred};

pub const HANDLERS: &[Handler] = &[Handler::effect("LifesFinale.LifesFinaleEffect", apply)];

/// Destroys all creatures, searches the target opponent's library for up to three creature cards, puts them into that
/// opponent's graveyard, then shuffles that library.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let creatures: Vec<ObjId> =
        game.battlefield.iter().copied().filter(|&p| game.has_type(p, CardType::Creature)).collect();
    for creature in creatures {
        if game.obj(creature).zone == Zone::Battlefield {
            destroy(game, creature);
        }
    }
    let you = cx.controller();
    let Some(opp) = cx.player(0) else { return Some(()) };
    let filter = Filter(vec![Pred::Type { t: CardType::Creature }]);
    let found = search_other_library(game, d, you, opp, &filter, 3, cx.source_id())?;
    for card in found {
        if game.obj(card).zone == Zone::Library {
            game.move_to(card, Zone::Graveyard);
        }
    }
    let mut library = std::mem::take(&mut game.player_mut(opp).library);
    game.rng.shuffle(&mut library);
    game.player_mut(opp).library = library;
    Some(())
}

/// Searches `owner`'s library on behalf of `searcher` for up to `max` cards matching `filter`.
fn search_other_library(
    game: &mut Game,
    d: &mut dyn Decider,
    searcher: Seat,
    owner: Seat,
    filter: &Filter,
    max: usize,
    source: ObjId,
) -> Option<Vec<ObjId>> {
    if cards::cant_search_library(game, searcher, owner, source) {
        return Some(Vec::new());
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
    let mut chosen: Vec<ObjId> = Vec::new();
    loop {
        let before = chosen.len();
        loop {
            if let Some((_, so_far)) = &mut game.searching {
                so_far.clone_from(&chosen);
            }
            let left: Vec<ObjId> = possible.iter().copied().filter(|c| !chosen.contains(c)).collect();
            if chosen.len() >= max {
                break;
            }
            match ask(game, d, searcher, &Query::Cards { objs: left.clone(), required: false }) {
                Answer::Obj(o) if chosen.contains(&o) => chosen.retain(|c| *c != o),
                Answer::Obj(o) if left.contains(&o) => chosen.push(o),
                Answer::Stop => {
                    game.searching = None;
                    return None;
                }
                Answer::Bool(_) => break,
                _ => {}
            }
            if d.stopped() {
                game.searching = None;
                return None;
            }
        }
        if chosen.len() == before || chosen.len() >= max {
            break;
        }
    }
    game.searching = None;
    let sources = game.trigger_sources();
    let fired = game.triggers(sources, |_, _, you, t| matches!(t, Trigger::OpponentSearchesLibrary) && you != searcher);
    game.pending.extend(fired);
    Some(chosen)
}
