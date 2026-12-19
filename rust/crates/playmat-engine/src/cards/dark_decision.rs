//! Dark Decision: "Search the top 10 cards of your library for a nonland card, exile it, then shuffle. Until end of
//! turn, you may cast that card."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("DarkDecision.DarkDecisionEffect", apply)];

/// Searches the top 10 cards of the controller's library for a nonland card, exiles it so it may be cast until end
/// of turn, and shuffles the library.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let src = cx.source_id();
    if cards::cant_search_library(game, you, you, src) {
        return Some(());
    }
    let mut limit = 10usize;
    if let Some(n) = cards::search_limit(game, you, you) {
        limit = limit.min(n);
    }
    let mut shown: Vec<ObjId> = game.player(you).library.iter().take(limit).copied().collect();
    shown.sort_by(|a, b| game.obj(*a).name().cmp(game.obj(*b).name()));
    let matching: Vec<ObjId> = shown.iter().copied().filter(|&c| !game.obj(c).def.is(CardType::Land)).collect();
    let rule = item_rule(game, cx.item);
    game.searching = Some((shown.clone(), Vec::new()));
    let chosen = choose_cards(game, d, you, &shown, &matching, 0, 1, &rule);
    game.searching = None;
    let chosen = chosen?;
    if let Some(&card) = chosen.first() {
        game.move_to(card, Zone::Exile);
        if game.obj(card).zone == Zone::Exile {
            let turn = game.turn;
            let o = game.obj_mut(card);
            o.exiled_with = Some(cx.source);
            o.may_play = Some((you, turn));
            o.may_play_end_step = false;
            o.may_play_while = None;
            o.cast_only = true;
        }
    }
    let mut library = game.player(you).library.clone();
    game.rng.shuffle(&mut library);
    game.player_mut(you).library = library;
    Some(())
}
