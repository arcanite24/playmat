//! Edric, Spymaster of Trest: "Whenever a creature deals combat damage to one of your opponents, its controller may
//! draw a card."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::trigger(
    "EdricSpymasterOfTrest.EdricSpymasterOfTrestTriggeredAbility",
    "new DealsDamageToAPlayerAllTriggeredAbility(new DrawCardTargetEffect(1, true), StaticFilters.FILTER_PERMANENT_CREATURE, false, SetTargetPointer.PLAYER, true, false, TargetController.OPPONENT)",
    any_batch,
)];
