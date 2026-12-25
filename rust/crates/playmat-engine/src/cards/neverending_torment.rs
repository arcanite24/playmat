//! Neverending Torment: "Search target player's library for X cards, where X is the number of cards in your hand,
//! and exile them. Then that player shuffles."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("NeverendingTorment.NeverendingTormentEffect", apply)];

/// Searches the target player's library for up to X cards (X = cards in your hand), exiles them, then shuffles
/// that player's library.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(target_player) = cx.player(0) else {
        return Some(());
    };
    let you = cx.controller();
    let max = game.player(you).hand.len();
    let mut chosen: Vec<ObjId> = Vec::new();
    if !cant_search_library(game, you, target_player, cx.source_id()) {
        let mut shown = game.player(target_player).library.clone();
        if let Some(limit) = search_limit(game, you, target_player) {
            shown.truncate(limit);
        }
        let possible = shown.clone();
        shown.sort_by(|a, b| game.obj(*a).name().cmp(game.obj(*b).name()));
        let want = max.min(possible.len());
        game.searching = Some((shown, Vec::new()));
        let mut cancelled = false;
        while chosen.len() < want {
            let left: Vec<ObjId> = possible.iter().copied().filter(|c| !chosen.contains(c)).collect();
            if left.is_empty() {
                break;
            }
            if let Some((_, so_far)) = &mut game.searching {
                so_far.clone_from(&chosen);
            }
            match ask(game, d, you, &Query::Cards { objs: left.clone(), required: true }) {
                Answer::Obj(o) if chosen.contains(&o) => chosen.retain(|c| *c != o),
                Answer::Obj(o) if left.contains(&o) => chosen.push(o),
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
        let fired = game.triggers(sources, |_, _, p, t| {
            matches!(t, Trigger::OpponentSearchesLibrary) && p != you
        });
        game.pending.extend(fired);
    }
    for card in chosen {
        if game.obj(card).zone == Zone::Library {
            game.move_to(card, Zone::Exile);
        }
    }
    let mut library = game.player(target_player).library.clone();
    game.rng.shuffle(&mut library);
    game.player_mut(target_player).library = library;
    Some(())
}
