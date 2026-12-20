//! Ikra Shidiqi, the Usurper: "Menace. Whenever a creature you control deals combat damage to a player, you gain life
//! equal to that creature's toughness. Partner"

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::trigger(
        "IkraShidiqiTheUsurper.IkraShidiqiTheUsurperTriggeredAbility",
        "new DealsDamageToAPlayerAllTriggeredAbility(new IkraShidiqiTheUsurperGainLifeEffect(), StaticFilters.FILTER_CONTROLLED_CREATURE, false, SetTargetPointer.PERMANENT, true)",
        any_batch,
    ),
    Handler::effect("IkraShidiqiTheUsurper.IkraShidiqiTheUsurperGainLifeEffect", apply),
];

/// Gains life equal to the toughness of the creature that dealt combat damage (using last known toughness if it left
/// the battlefield before resolution).
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some((damager, zcc)) = cx.item.combat_damager else {
        return Some(());
    };
    let o = game.obj(damager);
    let toughness = if o.zone == Zone::Battlefield && o.zcc == zcc {
        game.power_toughness(damager).1
    } else if let Some(t) = o.toughness_lki {
        t
    } else {
        return Some(());
    };
    if toughness > 0 {
        gain_life(game, cx.controller(), toughness);
    }
    Some(())
}
