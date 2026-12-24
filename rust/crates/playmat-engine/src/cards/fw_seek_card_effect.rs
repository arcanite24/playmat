//! `SeekCardEffect(filter)`: put a random card matching `filter` from controller's library into their hand without
//! shuffling.

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("SeekCardEffect", apply).args(&["filter"])];

fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let Some(filter) = cx.filters.first() else {
        return Some(());
    };
    let matches: Vec<ObjId> = game
        .player(you)
        .library
        .iter()
        .copied()
        .filter(|&id| game.filter_matches(filter, you, Some(cx.source_id()), id))
        .collect();
    if matches.is_empty() {
        return Some(());
    }
    let idx = if matches.len() > 1 { game.rng.next_int_bound(matches.len() as i32) as usize } else { 0 };
    let card = matches[idx];
    game.move_to(card, Zone::Hand);
    Some(())
}
