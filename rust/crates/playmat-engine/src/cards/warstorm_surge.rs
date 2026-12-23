//! Warstorm Surge: "Whenever a creature you control enters, it deals damage equal to its power to any target."

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::trigger(
        "WarstormSurge.WarstormSurgeTriggeredAbility",
        "new EntersBattlefieldAllTriggeredAbility(Zone.BATTLEFIELD, new WarstormSurgeEffect(), StaticFilters.FILTER_CONTROLLED_CREATURE, false)",
        any_batch,
    ),
    Handler::effect("WarstormSurge.WarstormSurgeEffect", apply),
];

/// Has the entering creature deal damage equal to its power to the targeted player or permanent.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(creature) = cx.item.entering else { return Some(()) };
    let Some(target) = cx.target(0) else { return Some(()) };
    let power = game.power_toughness(creature).0;
    if power > 0 {
        deal_damage(game, creature, target, power, false);
    }
    Some(())
}
