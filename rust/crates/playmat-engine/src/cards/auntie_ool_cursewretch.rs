//! Auntie Ool, Cursewretch: "Ward -- Blight 2. Whenever one or more -1/-1 counters are put on a creature, draw a
//! card if you control that creature. If you don't control it, its controller loses 1 life."

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::trigger(
        "AuntieOolCursewretch.AuntieOolCursewretchTriggeredAbility",
        "new CountersAddedAllTriggeredAbility(new AuntieOolCursewretchEffect(), CounterType.M1M1, StaticFilters.FILTER_PERMANENT_CREATURE, TargetController.ANY, true)",
        any_batch,
    ),
    Handler::effect("AuntieOolCursewretch.AuntieOolCursewretchEffect", apply),
];

fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(Target::Obj(creature)) = cx.item.targets.first().and_then(|t| t.first()).copied() else {
        return Some(());
    };
    let ob = game.obj(creature);
    let controller =
        if ob.zone == Zone::Battlefield { ob.controller } else { ob.lki_controller.unwrap_or(ob.controller) };
    if controller == cx.controller() {
        draw(game, controller, 1);
    } else {
        lose_life_by(game, controller, 1, Some(cx.source_id()), false);
    }
    Some(())
}
