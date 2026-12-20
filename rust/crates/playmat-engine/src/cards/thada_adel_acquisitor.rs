//! Thada Adel, Acquisitor: "Islandwalk. Whenever Thada Adel, Acquisitor deals combat damage to a player, search that
//! player's library for an artifact card and exile it. Then that player shuffles. Until end of turn, you may play
//! that card."

use super::*;
use crate::card::{Filter, Pred};

pub const HANDLERS: &[Handler] = &[Handler::effect("ThadaAdelAcquisitor.ThadaAdelAcquisitorEffect", apply)];

/// Searches the damaged player's library for an artifact card, exiles it playable by the controller until end of turn,
/// then shuffles that player's library.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let src = cx.source_id();
    let Some(damaged) = cx.player(0) else { return Some(()) };
    if game.player(damaged).lost {
        return Some(());
    }
    let filter = Filter(vec![Pred::Type { t: CardType::Artifact }]);
    let mut chosen = None;
    if !cards::cant_search_library(game, you, damaged, src) {
        let mut library = game.player(damaged).library.clone();
        if let Some(n) = cards::search_limit(game, you, damaged) {
            library.truncate(n);
        }
        let mut shown = library.clone();
        shown.sort_by(|a, b| game.obj(*a).name().cmp(game.obj(*b).name()));
        game.searching = Some((shown, Vec::new()));
        let possible: Vec<ObjId> =
            library.iter().copied().filter(|&c| game.filter_matches(&filter, you, Some(src), c)).collect();
        chosen = loop {
            match ask(game, d, you, &Query::Cards { objs: possible.clone(), required: false }) {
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
        if damaged != you {
            let sources = game.trigger_sources();
            let fired = game.triggers(sources, |_, _, seat, t| {
                matches!(t, Trigger::OpponentSearchesLibrary) && seat != you
            });
            game.pending.extend(fired);
        }
    }
    if let Some(card) = chosen {
        if game.obj(card).zone == Zone::Library {
            game.move_to(card, Zone::Exile);
            if game.obj(card).zone == Zone::Exile {
                let turn = game.turn;
                let o = game.obj_mut(card);
                o.may_play = Some((you, turn));
                o.may_play_end_step = false;
                o.may_play_while = None;
                o.play_free = false;
                o.cast_only = false;
            }
        }
    }
    let mut library = std::mem::take(&mut game.player_mut(damaged).library);
    game.rng.shuffle(&mut library);
    game.player_mut(damaged).library = library;
    Some(())
}
