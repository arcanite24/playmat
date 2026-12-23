//! Bounty of the Deep: "If you have no land cards in your hand, seek a land card and a nonland card. Otherwise,
//! seek two nonland cards."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("BountyOfTheDeep.BountyOfTheDeepEffect", apply)
    .filters(&["StaticFilters.FILTER_CARD_LAND", "StaticFilters.FILTER_CARD_NON_LAND"])];

fn seek_one(game: &mut Game, you: Seat, source: ObjId, filter: &Filter) {
    let matches: Vec<ObjId> = game
        .player(you)
        .library
        .iter()
        .copied()
        .filter(|&id| game.filter_matches(filter, you, Some(source), id))
        .collect();
    if matches.is_empty() {
        return;
    }
    let idx = game.rng.next_int_bound(matches.len() as i32) as usize;
    game.move_to(matches[idx], Zone::Hand);
}

fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let (Some(land_filter), Some(nonland_filter)) = (cx.filters.first(), cx.filters.get(1)) else {
        return Some(());
    };
    let has_land = game.player(you).hand.iter().any(|&c| game.obj(c).def.is(CardType::Land));
    if !has_land {
        seek_one(game, you, cx.source_id(), land_filter);
    } else {
        seek_one(game, you, cx.source_id(), nonland_filter);
    }
    seek_one(game, you, cx.source_id(), nonland_filter);
    Some(())
}
