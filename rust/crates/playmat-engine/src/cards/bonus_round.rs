//! Bonus Round: "Until end of turn, whenever a player casts an instant or sorcery spell, that player copies it and
//! may choose new targets for the copy."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::trigger(
    "BonusRound.BonusRoundDelayedTriggeredAbility",
    "new SpellCastAllTriggeredAbility(new CopyTargetStackObjectEffect(true, true, true), StaticFilters.FILTER_SPELL_AN_INSTANT_OR_SORCERY, false, SetTargetPointer.SPELL)",
    any_batch,
)];
