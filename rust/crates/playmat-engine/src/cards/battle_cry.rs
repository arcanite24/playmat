//! Battle Cry: "Untap all white creatures you control. Whenever a creature blocks this turn, it gets +0/+1 until end
//! of turn."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::trigger(
    "BattleCry.BattleCryTriggeredAbility",
    "new BlocksAllTriggeredAbility(new BoostTargetEffect(0, 1, Duration.EndOfTurn), false, StaticFilters.FILTER_PERMANENT_CREATURE, SetTargetPointer.PERMANENT)",
    any_batch,
)];
