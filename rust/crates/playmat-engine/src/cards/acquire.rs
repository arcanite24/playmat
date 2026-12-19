//! Acquire: "Search target opponent's library for an artifact card, put that card onto the battlefield under your
//! control, then shuffle."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("Acquire.AcquireEffect", apply)];

/// Search the target opponent's library for an artifact card, put it onto the battlefield under your control, then
/// that opponent shuffles their library (even if the search was prevented or nothing was chosen).
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(opponent) = cx.player(0) else {
        return Some(());
    };
    let you = cx.controller();
    let mut chosen = None;
    if !cant_search_library(game, you, opponent, cx.source_id()) {
        let mut shown = game.player(opponent).library.clone();
        if let Some(limit) = search_limit(game, you, opponent) {
            shown.truncate(limit);
        }
        let possible: Vec<ObjId> =
            shown.iter().copied().filter(|&c| game.has_type(c, CardType::Artifact)).collect();
        shown.sort_by(|a, b| game.obj(*a).name().cmp(game.obj(*b).name()));
        game.searching = Some((shown, Vec::new()));
        let mut cancelled = false;
        loop {
            match ask(game, d, you, &Query::Cards { objs: possible.clone(), required: false }) {
                Answer::Obj(o) if possible.contains(&o) => {
                    chosen = Some(o);
                    break;
                }
                Answer::Bool(_) => break,
                Answer::Stop => {
                    cancelled = true;
                    break;
                }
                _ => {}
            }
            if d.stopped() {
                cancelled = true;
                break;
            }
        }
        game.searching = None;
        if cancelled {
            return None;
        }
        let sources = game.trigger_sources();
        let fired =
            game.triggers(sources, |_, _, p, t| matches!(t, Trigger::OpponentSearchesLibrary) && p != you);
        game.pending.extend(fired);
    }
    if let Some(card) = chosen {
        if game.obj(card).zone == Zone::Library {
            put_onto_battlefield(game, d, card, you);
        }
    }
    let mut library = game.player(opponent).library.clone();
    game.rng.shuffle(&mut library);
    game.player_mut(opponent).library = library;
    Some(())
}
