//! Doran, Besieged by Time: "Each creature spell you cast with toughness greater than its power costs {1} less to
//! cast. Whenever a creature you control attacks or blocks, it gets +X/+X until end of turn, where X is the
//! difference between its power and toughness."

use super::*;
use crate::card::Amount;

pub const HANDLERS: &[Handler] = &[
    Handler::trigger(
        "DoranBesiegedByTime.DoranBesiegedByTimeTriggeredAbility",
        "new OrTriggeredAbility(Zone.BATTLEFIELD, new DoranBesiegedByTimeEffect(), false, \"Whenever a creature you control attacks or blocks, \", new AttacksAllTriggeredAbility(null, false, StaticFilters.FILTER_CONTROLLED_CREATURE, SetTargetPointer.PERMANENT, false), new BlocksAllTriggeredAbility(null, false, StaticFilters.FILTER_CONTROLLED_CREATURE, SetTargetPointer.PERMANENT))",
        any_batch,
    ),
    Handler::effect("DoranBesiegedByTime.DoranBesiegedByTimeEffect", apply),
];

/// Gives the attacking or blocking creature +X/+X until end of turn, where X is |toughness - power|.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(perm) = cx.obj(0) else {
        return Some(());
    };
    if game.obj(perm).zone != Zone::Battlefield {
        return Some(());
    }
    let (p, t) = game.power_toughness(perm);
    let diff = (t - p).abs();
    if diff < 1 {
        return Some(());
    }
    let eff = EffectDef::BoostTargetEffect {
        power: Amount::Fixed(diff),
        toughness: Amount::Fixed(diff),
        duration: Duration::EndOfTurn,
    };
    cx.run_on(game, d, &[eff], vec![Target::Obj(perm)]);
    Some(())
}
