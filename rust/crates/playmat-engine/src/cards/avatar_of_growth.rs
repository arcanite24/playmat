//! Avatar of Growth: "When this creature enters, each player searches their library for up to two basic land cards,
//! puts them onto the battlefield, then shuffles."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("AvatarOfGrowth.AvatarOfGrowthSearchEffect", apply)
    .filters(&["StaticFilters.FILTER_CARD_BASIC_LAND"])];

/// Each living player in turn order starting from the controller searches for up to two basic lands; all chosen
/// cards enter the battlefield simultaneously under their owners' control, then each player shuffles their library.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(filter) = cx.filters.first() else { return Some(()) };
    let n = game.seats();
    let order: Vec<Seat> = (0..n).map(|k| (cx.controller() + k) % n).filter(|s| !game.player(*s).lost).collect();
    let mut to_battlefield = Vec::new();
    for &seat in &order {
        let chosen = search_library(game, d, seat, filter, 0, 2, cx.source_id())?;
        to_battlefield.extend(chosen);
    }
    if !to_battlefield.is_empty() {
        game.entering_together = to_battlefield.clone();
        let pending_before = game.pending.len();
        for &c in &to_battlefield {
            let owner = game.obj(c).owner;
            enter_battlefield(game, d, c, owner, false);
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
    for &seat in &order {
        let mut library = game.player(seat).library.clone();
        game.rng.shuffle(&mut library);
        game.player_mut(seat).library = library;
    }
    Some(())
}
