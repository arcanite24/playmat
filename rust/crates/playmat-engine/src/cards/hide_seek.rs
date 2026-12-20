//! Hide // Seek: Seek: "Search target opponent's library for a card and exile it. You gain life equal to its mana
//! value. Then that player shuffles."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("HideSeek.SeekEffect", apply)];

/// Searches target opponent's library for a card, exiles it, gains life equal to its mana value, then shuffles
/// that opponent's library (even if the search was prevented or nothing was chosen).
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
        let possible = shown.clone();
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
            let mv = game.obj(card).def.mana_value() as i32;
            game.move_to(card, Zone::Exile);
            gain_life(game, you, mv);
        }
    }
    let mut library = game.player(opponent).library.clone();
    game.rng.shuffle(&mut library);
    game.player_mut(opponent).library = library;
    Some(())
}
