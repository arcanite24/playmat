//! Beck // Call: Beck: "Whenever a creature enters the battlefield this turn, you may draw a card."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::trigger(
    "BeckCall.BeckTriggeredAbility",
    "new EntersBattlefieldAllTriggeredAbility(new DrawCardSourceControllerEffect(1), StaticFilters.FILTER_PERMANENT_CREATURE, true)",
    any_batch,
)];
