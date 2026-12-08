//! `GainControlAllEffect(Duration.Custom, filter)`: "gain control of all <filter>" for good (Gruul Charm's "all
//! permanents you own", Tribute to Horobi's back face)

use super::*;

pub const HANDLERS: &[Handler] =
    &[Handler::effect("GainControlAllEffect", apply).args(&["one_of:Duration.Custom", "filter", "one_of:opponent.getId()"])];

/// each permanent of the filter as it resolves gets its own `GainControlTargetEffect` (a fixed target), in
/// battlefield order
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let to = if cx.args.get(2).is_some_and(|a| a == "opponent.getId()") {
        let Some(opp) = cx.player(0) else { return Some(()) };
        opp
    } else {
        you
    };
    let filter = cx.filters.last().cloned().unwrap_or_default();
    let all: Vec<ObjId> = game
        .battlefield
        .iter()
        .copied()
        .filter(|b| game.filter_matches(&filter, you, Some(cx.source_id()), *b))
        .collect();
    let item = StackItem { controller: to, ..cx.item.clone() };
    for o in all {
        let e = EffectDef::GainControlTargetEffect { duration: "Custom".into() };
        apply_each_effect(game, d, &item, &[e], &[vec![Target::Obj(o)]], cx.source);
    }
    Some(())
}
