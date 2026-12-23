//! Gravity Well: "Whenever a creature with flying attacks, it loses flying until end of turn."

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::trigger(
        "GravityWell.GravityWellTriggeredAbility",
        "new AttacksAllTriggeredAbility(new GravityWellEffect(), false, StaticFilters.FILTER_PERMANENT_CREATURE, SetTargetPointer.PERMANENT, false, false)",
        has_flying,
    ),
    Handler::effect("GravityWell.GravityWellEffect", apply),
];

fn has_flying(game: &Game, item: &StackItem) -> bool {
    let Some(Target::Obj(attacker)) = item.targets.first().and_then(|ts| ts.first().copied()) else {
        return false;
    };
    game.obj(attacker).zone == Zone::Battlefield && game.has_ability(attacker, &AbilityDef::FlyingAbility)
}

fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(target) = cx.obj(0) else {
        return Some(());
    };
    if game.obj(target).zone != Zone::Battlefield {
        return Some(());
    }
    let zcc = game.obj(target).zcc;
    let turn = game.turn;
    game.lost_until_eot.retain(|(_, _, _, t)| *t == turn);
    game.lost_until_eot.push((target, zcc, AbilityDef::FlyingAbility, turn));
    Some(())
}
