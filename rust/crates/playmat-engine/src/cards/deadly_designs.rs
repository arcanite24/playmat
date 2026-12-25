//! Deadly Designs: "{2}: Put a plot counter on Deadly Designs. Any player may activate this ability. When there
//! are five or more plot counters on Deadly Designs, sacrifice it. If you do, destroy up to two target creatures."

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::trigger(
        "DeadlyDesigns.DeadlyDesignsTriggerAbility",
        "StateTriggeredAbility",
        five_or_more_plot,
    ),
    Handler::effect("DeadlyDesigns.DeadlyDesignsEffect", apply),
];

fn five_or_more_plot(game: &Game, item: &StackItem) -> bool {
    let o = game.obj(item.card);
    o.zone == Zone::Battlefield && o.counter("plot") >= 5
}

fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    if !cx.source_on_battlefield(game) {
        return Some(());
    }
    let src = cx.source_id();
    sacrifice(game, src);
    if game.obj(src).zone == Zone::Battlefield && game.obj(src).zcc == cx.source.1 {
        return Some(());
    }
    for target in cx.objs(0) {
        destroy(game, target);
    }
    Some(())
}
