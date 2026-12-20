//! Clarion Ultimatum: "Choose five permanents you control. For each of those permanents, you may search your
//! library for a card with the same name as that permanent. Put those cards onto the battlefield tapped, then
//! shuffle your library."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("ClarionUltimatum.ClarionUltimatumEffect", apply)];

/// Chooses permanents matching XMage's `Math.max(permCount, 5)` target count, searches for up to one card per
/// distinct chosen name, puts them onto the battlefield tapped, then shuffles the library.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let src = cx.source_id();
    let mine: Vec<ObjId> =
        game.battlefield.iter().copied().filter(|&p| game.obj(p).controller == you).collect();
    let need = mine.len().max(5);
    let mut names: Vec<String> = Vec::new();
    if mine.len() >= need {
        let chosen = choose_cards(game, d, you, &mine, &mine, need, need, &item_rule(game, cx.item))?;
        for p in chosen {
            let name = game.obj(p).name().to_string();
            if !names.contains(&name) {
                names.push(name);
            }
        }
    }

    let mut found = Vec::new();
    if !names.is_empty() && !cards::cant_search_library(game, you, you, src) {
        let mut library = game.player(you).library.clone();
        if let Some(n) = cards::search_limit(game, you, you) {
            library.truncate(n);
        }
        let mut shown = library.clone();
        shown.sort_by(|a, b| game.obj(*a).name().cmp(game.obj(*b).name()));
        let max = names.len();
        game.searching = Some((shown, Vec::new()));
        let left_of = |game: &mut Game, chosen: &[ObjId]| -> Vec<ObjId> {
            let used: Vec<String> = chosen.iter().map(|&c| game.obj(c).name().to_string()).collect();
            if let Some((_, so_far)) = &mut game.searching {
                so_far.clear();
                so_far.extend_from_slice(chosen);
            }
            library
                .iter()
                .copied()
                .filter(|&c| {
                    !chosen.contains(&c) && {
                        let name = game.obj(c).name();
                        names.iter().any(|n| n == name) && !used.iter().any(|u| u == name)
                    }
                })
                .collect()
        };
        let mut stopped = false;
        loop {
            let left = left_of(game, &found);
            match ask(game, d, you, &Query::Cards { objs: left.clone(), required: false }) {
                Answer::Obj(o) if found.contains(&o) => found.retain(|c| *c != o),
                Answer::Obj(o) if left.contains(&o) => {
                    found.push(o);
                    if found.len() >= max || left_of(game, &found).is_empty() {
                        break;
                    }
                }
                Answer::Stop => {
                    stopped = true;
                    break;
                }
                Answer::Bool(_) => break,
                _ => {}
            }
            if d.stopped() {
                stopped = true;
                break;
            }
        }
        game.searching = None;
        if stopped {
            return None;
        }
        let sources = game.trigger_sources();
        let fired =
            game.triggers(sources, |_, _, seat, t| matches!(t, Trigger::OpponentSearchesLibrary) && seat != you);
        game.pending.extend(fired);
    }

    for card in found {
        if game.obj(card).zone == Zone::Library {
            enter_battlefield(game, d, card, you, false);
            if d.stopped() {
                return None;
            }
            if game.obj(card).zone == Zone::Battlefield {
                game.obj_mut(card).tapped = true;
            }
        }
    }
    let mut library = game.player(you).library.clone();
    game.rng.shuffle(&mut library);
    game.player_mut(you).library = library;
    Some(())
}
