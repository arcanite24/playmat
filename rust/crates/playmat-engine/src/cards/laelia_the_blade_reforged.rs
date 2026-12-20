//! Laelia, the Blade Reforged: "Haste. Whenever Laelia, the Blade Reforged attacks, exile the top card of your
//! library. You may play that card this turn. Whenever one or more cards are put into exile from your library and/or
//! your graveyard, put a +1/+1 counter on Laelia."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::trigger(
    "LaeliaTheBladeReforged.LaeliaTheBladeReforgedAddCountersTriggeredAbility",
    "new ZoneChangeBatchTriggeredAbility(new AddCountersSourceEffect(CounterType.P1P1.createInstance()), null, Zone.EXILED, StaticFilters.FILTER_CARD, TargetController.YOU, true)",
    from_library_or_graveyard,
)];

/// `checkEvent`: at least one card exiled in the batch came from your library or graveyard.
fn from_library_or_graveyard(_: &Game, item: &StackItem) -> bool {
    item.batch.iter().any(|(_, _, from)| matches!(*from, Zone::Library | Zone::Graveyard))
}
