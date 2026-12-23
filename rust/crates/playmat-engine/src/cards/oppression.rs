//! Oppression: "Whenever a player casts a spell, that player discards a card."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::trigger(
    "Oppression.OppressionTriggeredAbility",
    "new SpellCastAllTriggeredAbility(new DiscardTargetEffect(1), StaticFilters.FILTER_SPELL_A, false, SetTargetPointer.PLAYER)",
    any_batch,
)];
