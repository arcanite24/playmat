//! Synod Centurion: "When you control no other artifacts, sacrifice Synod Centurion."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::trigger(
    "SynodCenturion.SynodCenturionStateTriggeredAbility",
    "new ControlsPermanentsControllerTriggeredAbility(StaticFilters.FILTER_CONTROLLED_ANOTHER_ARTIFACT, ComparisonType.EQUAL_TO, 0, new SacrificeSourceEffect())",
    any_batch,
)];
