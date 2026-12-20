//! Scrapheap: "Whenever an artifact or enchantment is put into your graveyard from the battlefield, you gain 1 life."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::trigger(
    "Scrapheap.ScrapheapTriggeredAbility",
    "new PutIntoGraveFromBattlefieldAllTriggeredAbility(new GainLifeEffect(1), false, StaticFilters.FILTER_PERMANENT_ARTIFACT_OR_ENCHANTMENT, SetTargetPointer.NONE, true)",
    any_batch,
)];
