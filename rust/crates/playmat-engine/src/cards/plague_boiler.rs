//! Plague Boiler: "At the beginning of your upkeep, put a plague counter on Plague Boiler. {1}{B}{G}: Put a plague
//! counter on Plague Boiler or remove a plague counter from it. When Plague Boiler has three or more plague counters
//! on it, sacrifice it. If you do, destroy all nonland permanents."

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::effect("PlagueBoiler.PlagueBoilerEffect", add_or_remove),
    Handler::effect("PlagueBoiler.PlagueBoilerSacrificeDestroyEffect", sacrifice_and_destroy)
        .effects(&["new DestroyAllEffect(new FilterNonlandPermanent())"]),
    Handler::trigger(
        "PlagueBoiler.PlagueBoilerTriggeredAbility",
        "new CounterAddedAllTriggeredAbility(new PlagueBoilerSacrificeDestroyEffect(), CounterType.PLAGUE, StaticFilters.FILTER_PERMANENT, TargetController.ANY)",
        has_three_plague,
    ),
];

/// Adds a plague counter to Plague Boiler if it has none or the controller chooses yes; otherwise removes one.
fn add_or_remove(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let src = cx.source_id();
    if !cx.source_on_battlefield(game) {
        return Some(());
    }
    if game.obj(src).counter("plague") == 0
        || choose_use(game, d, you, "Put a plague counter on? (No removes one)")?
    {
        add_counters_by(game, src, "plague", 1, Some(you));
    } else {
        let o = game.obj_mut(src);
        o.add_counters("plague", -1);
        o.counters.retain(|(_, k)| *k > 0);
    }
    Some(())
}

/// Checks that a plague counter was added to this permanent and brought its count to three or more.
fn has_three_plague(game: &Game, item: &StackItem) -> bool {
    if game
        .resolving_item
        .as_ref()
        .is_some_and(|r| r.card == item.card && r.ability == item.ability)
    {
        return true;
    }
    let src = item.card;
    let target = item.targets.first().and_then(|ts| ts.first()).copied();
    target == Some(Target::Obj(src))
        && game.obj(src).zone == Zone::Battlefield
        && game.obj(src).counter("plague") >= 3
}

/// Sacrifices Plague Boiler; if it leaves the battlefield as a result, destroys all nonland permanents.
fn sacrifice_and_destroy(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let src = cx.source_id();
    if !cx.source_on_battlefield(game) {
        return Some(());
    }
    let zcc = game.obj(src).zcc;
    sacrifice(game, src);
    if game.obj(src).zone != Zone::Battlefield || game.obj(src).zcc != zcc {
        cx.run(game, d, cx.effects);
        if d.stopped() {
            return None;
        }
    }
    Some(())
}
