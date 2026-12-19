//! Doubling Chant: "For each creature you control, you may search your library for a creature card with the same name
//! as that creature. Put those cards onto the battlefield, then shuffle."

use super::*;
use std::collections::HashMap;

pub const HANDLERS: &[Handler] = &[Handler::effect("DoublingChant.DoublingChantEffect", apply)];

/// Searches the controller's library for up to one creature card per controlled creature sharing that creature's name,
/// puts them onto the battlefield, then shuffles.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let src = cx.source_id();
    let mut name_counts: HashMap<String, usize> = HashMap::new();
    let mut max = 0usize;
    for &p in game.battlefield.iter() {
        if game.obj(p).controller == you && game.has_type(p, CardType::Creature) {
            *name_counts.entry(game.obj(p).name().to_string()).or_insert(0) += 1;
            max += 1;
        }
    }

    let chosen = if cards::cant_search_library(game, you, you, src) {
        Vec::new()
    } else {
        let mut shown = game.player(you).library.clone();
        if let Some(limit) = cards::search_limit(game, you, you) {
            shown.truncate(limit);
        }
        shown.sort_by(|a, b| game.obj(*a).name().cmp(game.obj(*b).name()));
        let mut library = game.player(you).library.clone();
        if let Some(limit) = cards::search_limit(game, you, you) {
            library.truncate(limit);
        }
        let possible: Vec<ObjId> = library
            .into_iter()
            .filter(|&c| {
                game.obj(c).def.is(CardType::Creature) && name_counts.contains_key(game.obj(c).name())
            })
            .collect();
        game.searching = Some((shown, Vec::new()));
        let res = choose_doubling_chant(game, d, you, &possible, &name_counts, max);
        game.searching = None;
        let chosen = res?;
        let sources = game.trigger_sources();
        let fired =
            game.triggers(sources, |_, _, ctrl, t| matches!(t, Trigger::OpponentSearchesLibrary) && ctrl != you);
        game.pending.extend(fired);
        chosen
    };

    for c in chosen {
        if game.obj(c).zone == Zone::Library {
            put_onto_battlefield(game, d, c, you);
            if d.stopped() {
                return None;
            }
        }
    }
    let mut library = std::mem::take(&mut game.player_mut(you).library);
    game.rng.shuffle(&mut library);
    game.player_mut(you).library = library;
    Some(())
}

/// Interactive choice loop mirroring `search_library_cards` with `DoublingChantTarget`'s per-name multiplicity cap.
fn choose_doubling_chant(
    game: &mut Game,
    d: &mut dyn Decider,
    seat: Seat,
    possible: &[ObjId],
    name_counts: &HashMap<String, usize>,
    max: usize,
) -> Option<Vec<ObjId>> {
    if max == 0 {
        return Some(Vec::new());
    }
    let mut chosen: Vec<ObjId> = Vec::new();
    let left_of = |game: &mut Game, chosen: &[ObjId]| -> Vec<ObjId> {
        if let Some((_, so_far)) = &mut game.searching {
            so_far.clear();
            so_far.extend_from_slice(chosen);
        }
        let mut used: HashMap<&str, usize> = HashMap::new();
        for &c in chosen {
            *used.entry(game.obj(c).name()).or_insert(0) += 1;
        }
        possible
            .iter()
            .copied()
            .filter(|&c| {
                if chosen.contains(&c) {
                    return false;
                }
                let name = game.obj(c).name();
                let allowed = name_counts.get(name).copied().unwrap_or(0);
                let taken = used.get(name).copied().unwrap_or(0);
                allowed > taken
            })
            .collect()
    };
    loop {
        let before = chosen.len();
        let mut complete = false;
        loop {
            let left = left_of(game, &chosen);
            match ask(game, d, seat, &Query::Cards { objs: left.clone(), required: false }) {
                Answer::Obj(o) if chosen.contains(&o) => chosen.retain(|c| *c != o),
                Answer::Obj(o) if left.contains(&o) => {
                    chosen.push(o);
                    if chosen.len() >= max || left_of(game, &chosen).is_empty() {
                        complete = true;
                        break;
                    }
                }
                Answer::Stop => return None,
                Answer::Bool(_) => break,
                _ => {}
            }
            if d.stopped() {
                return None;
            }
        }
        if complete || chosen.is_empty() || chosen.len() == before {
            return Some(chosen);
        }
    }
}
