//! Prosper, Tome-Bound: "Pact Boon - Whenever you play a card from exile, create a Treasure token."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::trigger(
    "ProsperTomeBound.ProsperTomeBoundTriggeredAbility",
    "new PlayLandOrCastSpellTriggeredAbility(new CreateTokenEffect(new TreasureToken()), true, false)",
    any_batch,
)];
