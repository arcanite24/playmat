//! Nightmare Incursion: "Search target player's library for up to X cards, where X is the number of Swamps you
//! control, and exile them. Then that player shuffles."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("NightmareIncursion.NightmareIncursionEffect", apply)];

/// Counts Swamps you control, searches the targeted player's library for up to that many cards, exiles them, and
/// shuffles that player's library.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let src = cx.source_id();
    let Some(target_player) = cx.player(0) else { return Some(()) };
    let amount = game
        .battlefield
        .iter()
        .filter(|&&o| game.obj(o).controller == you && game.has_subtype(o, "Swamp"))
        .count();
    let chosen = search_other_library_multi(game, d, you, target_player, amount, src)?;
    for c in chosen {
        if game.obj(c).zone == Zone::Library {
            game.move_to(c, Zone::Exile);
        }
    }
    let mut library = std::mem::take(&mut game.player_mut(target_player).library);
    game.rng.shuffle(&mut library);
    game.player_mut(target_player).library = library;
    Some(())
}

/// Searches `owner`'s library on behalf of `searcher` for up to `max` cards (any card).
fn search_other_library_multi(
    game: &mut Game,
    d: &mut dyn Decider,
    searcher: Seat,
    owner: Seat,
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
    let chosen = choose_cards_rounds(game, d, searcher, &library, 0, max);
    game.searching = None;
    let sources = game.trigger_sources();
    let fired = game.triggers(sources, |_, _, you, t| matches!(t, Trigger::OpponentSearchesLibrary) && you != searcher);
    game.pending.extend(fired);
    chosen
}
