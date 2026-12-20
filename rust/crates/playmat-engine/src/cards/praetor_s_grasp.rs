//! Praetor's Grasp: "Search target opponent's library for a card and exile it face down. Then that player shuffles.
//! You may look at and play that card for as long as it remains exiled."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("PraetorsGrasp.PraetorsGraspEffect", apply)];

/// Searches target opponent's library for a card, exiles it face down playable by you for as long as it remains
/// exiled, then shuffles that opponent's library.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(opp) = cx.player(0) else { return Some(()) };
    let controller = cx.controller();
    let src = cx.source_id();
    let mut found = None;
    if !cards::cant_search_library(game, controller, opp, src) {
        let mut shown = game.player(opp).library.clone();
        if let Some(n) = cards::search_limit(game, controller, opp) {
            shown.truncate(n);
        }
        shown.sort_by(|a, b| game.obj(*a).name().cmp(game.obj(*b).name()));
        let min = 1.min(shown.len());
        game.searching = Some((shown.clone(), Vec::new()));
        let chosen = choose_cards(game, d, controller, &shown, &shown, min, 1, "card");
        game.searching = None;
        let chosen = chosen?;
        let sources = game.trigger_sources();
        let fired =
            game.triggers(sources, |_, _, you, t| matches!(t, Trigger::OpponentSearchesLibrary) && you != controller);
        game.pending.extend(fired);
        found = chosen.first().copied();
    }
    if let Some(card) = found {
        game.move_to(card, Zone::Exile);
        if game.obj(card).zone == Zone::Exile {
            game.exiled_for_source.push((cx.source.0, cx.source.1, card));
            let o = game.obj_mut(card);
            o.may_play = Some((controller, u32::MAX));
            o.may_play_end_step = false;
            o.may_play_while = None;
            o.any_mana = false;
            o.cast_only = false;
            o.exiled_face_down = true;
        }
    }
    let mut library = std::mem::take(&mut game.player_mut(opp).library);
    game.rng.shuffle(&mut library);
    game.player_mut(opp).library = library;
    Some(())
}
