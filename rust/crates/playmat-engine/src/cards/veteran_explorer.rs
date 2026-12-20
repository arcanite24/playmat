//! Veteran Explorer: "When Veteran Explorer dies, each player may search their library for up to two basic land cards,
//! put them onto the battlefield, then shuffle."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("VeteranExplorer.VeteranExplorerEffect", apply)
    .filters(&["StaticFilters.FILTER_CARD_BASIC_LAND"])];

/// Lets each player in turn order choose whether to search their library for up to two basic land cards, puts all
/// found lands onto the battlefield simultaneously under their owners' control, then shuffles each searching player's
/// library.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let src = cx.source_id();
    let basic_land = cx.filters.first()?.clone();
    let seats = game.seats();
    let mut using_players: Vec<Seat> = Vec::new();
    let mut to_battlefield: Vec<ObjId> = Vec::new();
    let msg = "Search your library for up to two basic land cards and put them onto the battlefield?";
    for offset in 0..seats {
        let p = (you + offset) % seats;
        if game.player(p).lost {
            continue;
        }
        if !choose_use(game, d, p, msg)? {
            continue;
        }
        using_players.push(p);
        let found = search_library(game, d, p, &basic_land, 0, 2, src)?;
        for c in found {
            if !to_battlefield.contains(&c) {
                to_battlefield.push(c);
            }
        }
    }
    if !to_battlefield.is_empty() {
        game.entering_together = to_battlefield.clone();
        let pending_before = game.pending.len();
        for &c in &to_battlefield {
            if game.obj(c).zone == Zone::Library {
                let owner = game.obj(c).owner;
                enter_battlefield(game, d, c, owner, false);
            }
        }
        game.entering_together.clear();
        if game.pending.len() > pending_before + 1 {
            let mut fired = game.pending.split_off(pending_before);
            let key = |g: &Game, t: &StackItem| {
                let event = t.entering.unwrap_or(t.card);
                let at = to_battlefield.iter().position(|c| *c == event).unwrap_or(to_battlefield.len());
                (at, g.trigger_key(t))
            };
            fired.sort_by_key(|t| key(game, t));
            game.pending.extend(fired);
        }
        if d.stopped() {
            return None;
        }
    }
    for p in using_players {
        let mut library = std::mem::take(&mut game.player_mut(p).library);
        game.rng.shuffle(&mut library);
        game.player_mut(p).library = library;
    }
    Some(())
}
