//! Turntimber Sower: "Whenever one or more land cards are put into your graveyard from anywhere, create a 0/1 green
//! Plant creature token. {G}, Sacrifice three creatures: Return target land card from your graveyard to your hand."

use super::*;

/// (`checkEvent`: a land card, by `game.getCard`, its owner the controller)
pub const HANDLERS: &[Handler] = &[Handler::trigger(
    "TurntimberSower.TurntimberSowerTriggeredAbility",
    "new ZoneChangeBatchTriggeredAbility(new CreateTokenEffect(new PlantToken()), null, Zone.GRAVEYARD, StaticFilters.FILTER_CARD_LAND, TargetController.YOU, true)",
    any_batch,
)];
