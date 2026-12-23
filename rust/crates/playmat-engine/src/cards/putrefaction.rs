//! Putrefaction: "Whenever a player casts a green or white spell, that player discards a card."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::trigger(
    "Putrefaction.PutrefactionTriggeredAbility",
    "new SpellCastAllTriggeredAbility(new DiscardTargetEffect(1), filterGreenOrWhiteSpell, false, SetTargetPointer.PLAYER)",
    any_batch,
)];
