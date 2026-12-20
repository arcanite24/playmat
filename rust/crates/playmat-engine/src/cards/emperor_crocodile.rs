//! Emperor Crocodile: "When you control no other creatures, sacrifice Emperor Crocodile."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::trigger(
    "EmperorCrocodile.EmperorCrocodileStateTriggeredAbility",
    "new ControlsPermanentsControllerTriggeredAbility(StaticFilters.FILTER_CONTROLLED_ANOTHER_CREATURE, ComparisonType.EQUAL_TO, 0, new SacrificeSourceEffect())",
    any_batch,
)];
