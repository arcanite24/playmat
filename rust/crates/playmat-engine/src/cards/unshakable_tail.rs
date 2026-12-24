//! Unshakable Tail: "When Unshakable Tail enters and at the beginning of your upkeep, surveil 1. Whenever one or
//! more creature cards are put into your graveyard from your library, investigate. {2}, Sacrifice a Clue: Return
//! Unshakable Tail from your graveyard to your hand."

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::trigger(
        "UnshakableTail.UnshakableTailSurveilTriggeredAbility",
        "new OrTriggeredAbility(Zone.BATTLEFIELD, new SurveilEffect(1, false), new EntersBattlefieldTriggeredAbility(null), new BeginningOfUpkeepTriggeredAbility(null))",
        any_batch,
    ),
    Handler::trigger(
        "UnshakableTail.UnshakableTailInvestigateTriggeredAbility",
        "new ZoneChangeBatchTriggeredAbility(new InvestigateEffect(), Zone.LIBRARY, Zone.GRAVEYARD, StaticFilters.FILTER_CARD_CREATURE, TargetController.YOU, true)",
        any_batch,
    ),
];
