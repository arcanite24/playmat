//! Cinderheart Giant: "When Cinderheart Giant dies, it deals 7 damage to a creature an opponent controls chosen at
//! random."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("CinderheartGiant.CinderheartGiantEffect", apply)
    .filters(&["StaticFilters.FILTER_OPPONENTS_PERMANENT_CREATURE"])];

/// Pick one creature an opponent controls at random (no RNG draw when there is only one) and deal 7 damage to it.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let src = cx.source_id();
    let Some(filter) = cx.filters.first() else {
        return Some(());
    };
    let candidates: Vec<ObjId> = game
        .battlefield
        .iter()
        .copied()
        .filter(|o| game.filter_matches(filter, you, Some(src), *o))
        .collect();
    if candidates.is_empty() {
        return Some(());
    }
    let idx = if candidates.len() < 2 { 0 } else { game.rng.next_int_bound(candidates.len() as i32) as usize };
    deal_damage(game, src, Target::Obj(candidates[idx]), 7, false);
    Some(())
}
