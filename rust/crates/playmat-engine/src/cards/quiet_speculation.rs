//! Quiet Speculation: "Search target player's library for up to three cards with flashback and put them into that
//! player's graveyard. Then the player shuffles." (`SearchLibraryPutInGraveEffect`)

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect(
    "QuietSpeculation.SearchLibraryPutInGraveEffect",
    apply,
)
.args(&["library_target"])];

fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let Some(target_player) = cx.player(0) else { return Some(()) };
    let source = cx.source_id();
    let Some(filter) = cx.filters.first() else { return Some(()) };
    let (min, max) = cx
        .args
        .first()
        .and_then(|s| s.split_once(' '))
        .and_then(|(lo, hi)| Some((lo.parse::<usize>().ok()?, hi.parse::<usize>().ok()?)))
        .unwrap_or((0, 3));

    if !cards::cant_search_library(game, you, target_player, source) {
        let mut shown = game.player(target_player).library.clone();
        if let Some(limit) = cards::search_limit(game, you, target_player) {
            shown.truncate(limit);
        }
        shown.sort_by(|a, b| game.obj(*a).name().cmp(game.obj(*b).name()));
        let eligible: Vec<ObjId> = shown
            .iter()
            .copied()
            .filter(|&c| game.filter_matches(filter, you, Some(source), c))
            .collect();
        game.searching = Some((shown, Vec::new()));
        let max_pick = max.min(eligible.len());
        let min_pick = min.min(eligible.len());
        let mut chosen: Vec<ObjId> = Vec::new();
        let mut cancelled = false;
        loop {
            let before = chosen.len();
            let mut complete = false;
            loop {
                if let Some((_, so_far)) = &mut game.searching {
                    so_far.clone_from(&chosen);
                }
                let left: Vec<ObjId> = eligible.iter().copied().filter(|c| !chosen.contains(c)).collect();
                match ask(game, d, you, &Query::Cards { objs: left.clone(), required: false }) {
                    Answer::Obj(o) if chosen.contains(&o) => chosen.retain(|c| *c != o),
                    Answer::Obj(o) if left.contains(&o) => {
                        chosen.push(o);
                        if chosen.len() >= max_pick || eligible.iter().all(|c| chosen.contains(c)) {
                            complete = true;
                            break;
                        }
                    }
                    Answer::Stop => {
                        cancelled = true;
                        break;
                    }
                    Answer::Bool(_) => break,
                    _ => {}
                }
                if d.stopped() {
                    cancelled = true;
                    break;
                }
            }
            if cancelled || complete || chosen.is_empty() || chosen.len() < min_pick || chosen.len() == before {
                break;
            }
        }
        game.searching = None;
        if cancelled {
            return None;
        }
        if chosen.len() < min_pick {
            chosen.clear();
        }
        let sources = game.trigger_sources();
        let fired = game.triggers(sources, |_, _, p, t| {
            matches!(t, Trigger::OpponentSearchesLibrary) && p != you
        });
        game.pending.extend(fired);
        if !chosen.is_empty() {
            let zcc = game.obj(source).zcc;
            let shown_cards = chosen.iter().map(|&c| (c, Zone::Library)).collect();
            game.revealed.push(crate::state::Revealed { source, zcc, paren: false, cards: shown_cards });
            for card in chosen {
                if game.obj(card).zone == Zone::Library {
                    game.move_to(card, Zone::Graveyard);
                }
            }
        }
    }
    let mut lib = game.player(you).library.clone();
    game.rng.shuffle(&mut lib);
    game.player_mut(you).library = lib;
    Some(())
}
