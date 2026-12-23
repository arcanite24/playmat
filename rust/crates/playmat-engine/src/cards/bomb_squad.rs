//! Bomb Squad: "{T}: Put a fuse counter on target creature. At the beginning of your upkeep, put a fuse counter on
//! each creature with a fuse counter on it. Whenever a creature has four or more fuse counters on it, remove all
//! fuse counters from it and destroy it. That creature deals 4 damage to its controller."

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::effect("BombSquad.BombSquadBeginningEffect", upkeep_add_fuse),
    Handler::effect("BombSquad.BombSquadDamgeEffect", detonate),
    Handler::trigger(
        "BombSquad.BombSquadTriggeredAbility",
        "new CounterAddedAllTriggeredAbility(new BombSquadDamgeEffect(), CounterType.FUSE, StaticFilters.FILTER_PERMANENT_CREATURE, TargetController.ANY)",
        has_four_fuse,
    ),
];

fn upkeep_add_fuse(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let targets: Vec<ObjId> = game
        .battlefield
        .iter()
        .copied()
        .filter(|&id| game.has_type(id, CardType::Creature) && game.obj(id).counter("fuse") > 0)
        .collect();
    for id in targets {
        put_counters(game, id, "fuse", 1, you);
    }
    Some(())
}

fn has_four_fuse(game: &Game, item: &StackItem) -> bool {
    let Some(Target::Obj(id)) = item.targets.first().and_then(|g| g.first()) else {
        return false;
    };
    game.obj(*id).zone == Zone::Battlefield && game.obj(*id).counter("fuse") >= 4
}

fn detonate(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(id) = cx.obj(0) else {
        return Some(());
    };
    let ctrl = game.obj(id).controller;
    if game.obj(id).zone == Zone::Battlefield {
        game.obj_mut(id).counters.retain(|(name, _)| name != "fuse");
        destroy(game, id);
    }
    deal_damage(game, cx.source_id(), Target::Player(ctrl), 4, false);
    Some(())
}
