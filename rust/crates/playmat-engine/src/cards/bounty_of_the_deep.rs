//! Bounty of the Deep: "If you have no land cards in your hand, seek a land card and a nonland card. Otherwise,
//! seek two nonland cards."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("BountyOfTheDeep.BountyOfTheDeepEffect", apply)
    .filters(&["StaticFilters.FILTER_CARD_LAND", "StaticFilters.FILTER_CARD_NON_LAND"])];

fn seek_pick(game: &mut Game, you: Seat, source: ObjId, filter: &Filter, already: &[ObjId]) -> Option<ObjId> {
    let matches: Vec<ObjId> = game
        .player(you)
        .library
        .iter()
        .copied()
        .filter(|id| !already.contains(id) && game.filter_matches(filter, you, Some(source), *id))
        .collect();
    if matches.is_empty() {
        return None;
    }
    let idx = if matches.len() > 1 { game.rng.next_int_bound(matches.len() as i32) as usize } else { 0 };
    Some(matches[idx])
}

fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let (Some(land_filter), Some(nonland_filter)) = (cx.filters.first(), cx.filters.get(1)) else {
        return Some(());
    };
    let has_land = game.player(you).hand.iter().any(|&c| game.obj(c).def.is(CardType::Land));
    let first_filter = if has_land { nonland_filter } else { land_filter };
    let mut sought = Vec::new();
    if let Some(c) = seek_pick(game, you, cx.source_id(), first_filter, &sought) {
        sought.push(c);
    }
    if let Some(c) = seek_pick(game, you, cx.source_id(), nonland_filter, &sought) {
        sought.push(c);
    }
    for card in sought {
        game.move_to(card, Zone::Hand);
    }
    Some(())
}
