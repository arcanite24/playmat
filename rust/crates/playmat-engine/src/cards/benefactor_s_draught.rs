//! Benefactor's Draught: "Untap all creatures. Until end of turn, whenever a creature an opponent controls blocks,
//! draw a card. Draw a card."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::trigger(
    "BenefactorsDraught.BenefactorsDraughtTriggeredAbility",
    "new BlocksAllTriggeredAbility(new DrawCardSourceControllerEffect(1), false, StaticFilters.FILTER_OPPONENTS_PERMANENT_CREATURES)",
    any_batch,
)];
