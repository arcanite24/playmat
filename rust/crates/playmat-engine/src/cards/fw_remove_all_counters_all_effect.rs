//! `RemoveAllCountersAllEffect(counterType, filter)`: remove all counters of `counterType` from all permanents
//! matching `filter` (Aurification, Sporogenesis, Mine Layer).

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::effect("RemoveAllCountersAllEffect", apply).args(&["counter_type", "filter"]),
];

fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let Some(name) = cx.args.first().map(|s| s.as_str()) else {
        return Some(());
    };
    let Some(filter) = cx.filters.first() else {
        return Some(());
    };
    let targets = matching(game, filter, you, cx.source_id());
    for o in targets {
        game.obj_mut(o).counters.retain(|(n, _)| n != name);
    }
    Some(())
}
